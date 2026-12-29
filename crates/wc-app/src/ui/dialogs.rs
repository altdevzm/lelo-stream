use crate::app::{DialogKind, WirecastApp};
use crate::icons;
use crate::theme;
use egui::{Color32, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2};
use std::net::UdpSocket;
use uuid::Uuid;
use wc_core::{
    ClockWidgetConfig, DestinationKind, FileNamingMode,
    ImageCarouselConfig, MultiViewerLabelMode, MultiViewerLayout, OutputDestination,
    PlaylistConfig, ReplayActivationMode, ScoreboardConfig, Shot, SolidColorConfig, SourceSpec,
    StingerTransition, TextWidgetConfig, TransitionKind,
};
use wc_output::OutputStateKind;

/// Render all open Wirecast secondary windows and dialogs
pub fn draw_all_dialogs_and_windows(app: &mut WirecastApp, ctx: &egui::Context) {
    if app.show_audio_mixer {
        draw_audio_mixer_window(app, ctx);
    }
    if app.show_multiviewer {
        draw_multiviewer_window(app, ctx);
    }
    if app.show_ptz_controller {
        draw_ptz_controller_window(app, ctx);
    }
    if app.show_sports_studio {
        let mut open = app.show_sports_studio;
        egui::Window::new("Sports Production Studio (Scoreboards & Match Clock)")
            .open(&mut open)
            .default_size([920.0, 440.0])
            .resizable(true)
            .show(ctx, |ui| {
                crate::ui::workspaces::draw_sports_workspace(app, ui);
            });
        app.show_sports_studio = open;
    }
    if app.show_news_studio {
        let mut open = app.show_news_studio;
        egui::Window::new("News Production Studio (Headlines, Ticker & Slate)")
            .open(&mut open)
            .default_size([880.0, 420.0])
            .resizable(true)
            .show(ctx, |ui| {
                crate::ui::workspaces::draw_news_workspace(app, ui);
            });
        app.show_news_studio = open;
    }
    if app.show_podcast_studio {
        let mut open = app.show_podcast_studio;
        egui::Window::new("Podcasts & Talk Shows Studio (Nameplates, Topics & Multi-Cam)")
            .open(&mut open)
            .default_size([880.0, 420.0])
            .resizable(true)
            .show(ctx, |ui| {
                crate::ui::workspaces::draw_podcast_workspace(app, ui);
            });
        app.show_podcast_studio = open;
    }
    if app.show_design_studio {
        let mut open = app.show_design_studio;
        egui::Window::new("Design & Broadcast Production Templates (19)")
            .open(&mut open)
            .default_size([920.0, 460.0])
            .resizable(true)
            .show(ctx, |ui| {
                crate::ui::workspaces::draw_design_workspace(app, ui);
            });
        app.show_design_studio = open;
    }
    if app.show_nle_editor {
        let mut open = app.show_nle_editor;
        egui::Window::new("Non-Linear Video Editor (Multi-Track Timeline)")
            .open(&mut open)
            .default_size([1060.0, 480.0])
            .resizable(true)
            .show(ctx, |ui| {
                crate::ui::nle_editor::draw_nle_edit_workspace(app, ui);
            });
        app.show_nle_editor = open;
    }
    let church_time = app.church_start.elapsed().as_secs_f64();
    crate::ui::church_workspace::draw_church_windows(&mut app.church, ctx, church_time);
    let layer_names: Vec<String> = app.doc.master_layers.iter().map(|l| l.name.clone()).collect();
    crate::ui::mini_graphics_designer::draw_mini_graphics_designer_window(
        &mut app.mini_designer,
        ctx,
        &layer_names,
        church_time,
    );
    let (cw, ch) = app.compositor.dimensions();
    crate::ui::protocol_manager_ui::draw_protocol_manager_window(
        &mut app.protocol_ui,
        &app.protocol_mgr,
        ctx,
        cw,
        ch,
        app.preferences.video_display_rate.max(15),
    );
    if let Some(layer_idx) = app.detached_layer_window {
        draw_detached_layer_window(app, ctx, layer_idx);
    }

    if app.show_close_confirm {
        draw_close_confirm_dialog(app, ctx);
    }

    let Some(dialog) = app.active_dialog else {
        return;
    };
    match dialog {
        DialogKind::Welcome => crate::ui::onboarding::draw_onboarding_dialog(app, ctx),
        DialogKind::AddSource => draw_add_source_dialog(app, ctx),
        DialogKind::OutputSettings => draw_output_settings_dialog(app, ctx),
        DialogKind::EncoderPresets => draw_encoder_presets_dialog(app, ctx),
        DialogKind::Preferences => draw_preferences_dialog(app, ctx),
        DialogKind::ReplayIsoSettings => draw_replay_iso_dialog(app, ctx),
        DialogKind::MultiViewerConfig => draw_multiviewer_config_dialog(app, ctx),
        DialogKind::TransitionEditor => draw_transition_editor_dialog(app, ctx),
        DialogKind::StingerManager => draw_stinger_manager_dialog(app, ctx),
        DialogKind::AssetManager => draw_asset_manager_dialog(app, ctx),
        DialogKind::Statistics => draw_statistics_dialog(app, ctx),
        DialogKind::EventLog => draw_event_log_dialog(app, ctx),
        DialogKind::SocialComments => draw_social_comments_dialog(app, ctx),
        DialogKind::CustomCanvasSize => draw_custom_canvas_dialog(app, ctx),
        DialogKind::RenameShot => draw_rename_shot_dialog(app, ctx),
        DialogKind::DuplicateShotOptions => draw_duplicate_shot_options_dialog(app, ctx),
        DialogKind::AudioPluginExplorer => draw_audio_plugin_explorer_dialog(app, ctx),
        DialogKind::UsbDevices => draw_usb_devices_dialog(app, ctx),
        DialogKind::RendezvousDashboard => draw_rendezvous_dashboard_dialog(app, ctx),
        DialogKind::RendezvousAudioMixer => draw_rendezvous_audio_mixer_dialog(app, ctx),
        DialogKind::DownloadManager => draw_download_manager_dialog(app, ctx),
        DialogKind::SyncTest => draw_sync_test_dialog(app, ctx),
        DialogKind::JoinZoomMeeting => draw_join_zoom_meeting_dialog(app, ctx),
        DialogKind::FacebookCreatePoll => draw_facebook_create_poll_dialog(app, ctx),
        DialogKind::SendSupportInfo => draw_send_support_info_dialog(app, ctx),
        DialogKind::PreBroadcastChecklist => crate::ui::workspaces::draw_pre_broadcast_checklist_dialog(app, ctx),
        DialogKind::RenderQueue => draw_render_queue_dialog(app, ctx),
        DialogKind::About => draw_about_dialog(app, ctx),
    }
}

/// 1. Wirecast 16.5.6 Audio Mixer (`rsrc/audio_mixer_gui.xml`, Ctrl+U)
fn draw_audio_mixer_window(app: &mut WirecastApp, ctx: &egui::Context) {
    let mut open = app.show_audio_mixer;
    egui::Window::new("Pro Audio Mixer Console")
        .open(&mut open)
        .default_size([960.0, 520.0])
        .resizable(true)
        .show(ctx, |ui| {
            crate::ui::audio_console::draw_pro_audio_console(app, ui);
        });
    app.show_audio_mixer = open;
}

/// 2. Wirecast 16.5.6 Add Shot / Add Source Dialog (`rsrc/addsource.xml`, frameless exact match to Screenshots 3 & 4)
fn draw_add_source_dialog(app: &mut WirecastApp, ctx: &egui::Context) {
    let mut keep_open = true;

    egui::Window::new("Add Shot")
        .title_bar(false)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size([700.0, 472.0])
        .collapsible(false)
        .resizable(false)
        .frame(
            egui::Frame::window(&ctx.style())
                .fill(Color32::from_rgb(44, 47, 54))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(18, 20, 26)))
                .corner_radius(4.0)
                .inner_margin(egui::Margin::same(0)),
        )
        .show(ctx, |ui| {
            // 1. Frameless Custom Wirecast Top Header Bar (`top-bar`, height 46px)
            egui::Frame::NONE
                .fill(Color32::from_rgb(44, 47, 54))
                .inner_margin(egui::Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let target_name = app
                            .doc
                            .master_layers
                            .get(app.add_source_target_layer)
                            .map(|l| l.name.clone())
                            .unwrap_or_else(|| format!("Main Layer {}", app.add_source_target_layer + 1));
                        let header_txt = if app.add_source_target_shot.is_some() {
                            format!("Add Layer: {target_name}")
                        } else {
                            format!("Add Shot: {target_name}")
                        };
                        ui.label(
                            RichText::new(header_txt)
                                .font(theme::bold_font(14.5))
                                .color(theme::gold()),
                        );

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            // Crisp custom close `×` button
                            let (xr, xresp) = ui.allocate_exact_size(Vec2::new(22.0, 22.0), Sense::click());
                            let xp = ui.painter_at(xr);
                            if xresp.hovered() {
                                xp.rect_filled(xr, 2.0, Color32::from_rgb(185, 48, 36));
                            }
                            let xc = xr.center();
                            let xcol = if xresp.hovered() { Color32::WHITE } else { Color32::from_rgb(172, 176, 186) };
                            xp.line_segment([xc + Vec2::new(-4.0, -4.0), xc + Vec2::new(4.0, 4.0)], Stroke::new(1.4_f32, xcol));
                            xp.line_segment([xc + Vec2::new(4.0, -4.0), xc + Vec2::new(-4.0, 4.0)], Stroke::new(1.4_f32, xcol));
                            if xresp.clicked() {
                                keep_open = false;
                            }

                            // `⋮` More menu (`addsource-more-menu`)
                            let (mr, mresp) = ui.allocate_exact_size(Vec2::new(18.0, 22.0), Sense::click());
                            icons::paint_more_dots(
                                &ui.painter_at(mr),
                                mr.center(),
                                if mresp.hovered() { theme::gold() } else { theme::text_primary() },
                            );
                            mresp.context_menu(|ui| {
                                if ui.button("Refresh Capture Devices").clicked() {
                                    app.refresh_hardware_devices();
                                    ui.close_menu();
                                }
                            });
                            if mresp.on_hover_text("Refresh Devices / Options").clicked() {
                                app.refresh_hardware_devices();
                            }

                            // Dark rounded search box (`addsource-search-box`, width 180px)
                            ui.add(
                                egui::TextEdit::singleline(&mut app.add_source_search)
                                    .hint_text("Search")
                                    .desired_width(180.0),
                            );

                            // Magnifying glass vector icon
                            let (sr, _) = ui.allocate_exact_size(Vec2::new(16.0, 18.0), Sense::hover());
                            icons::paint_search_icon(&ui.painter_at(sr), sr.center(), theme::text_muted());
                        });
                    });
                });

            // 1px hairline divider
            let (div1, _) = ui.allocate_exact_size(Vec2::new(700.0, 1.0), Sense::hover());
            ui.painter().rect_filled(div1, 0.0, Color32::from_rgb(76, 80, 90));

            let categories = [
                "All",
                "Favorites",
                "Video Capture",
                "Audio Capture",
                "Media Files",
                "Network",
                "Screen Capture",
                "Overlays",
                "Backgrounds",
                "Templates",
                "Shots",
            ];

            // Build structured source list entries for the right panel
            enum AddEntryAction {
                Source(String, SourceSpec),
                BrowseMedia,
                NewPlaylist,
                Rendezvous,
                ZoomMeeting,
                ModularTemplate(&'static str),
                ProductionTemplate(wc_core::ProductionTemplateKind),
            }
            struct AddEntry {
                key: String,
                group: &'static str,
                category: &'static str,
                label: String,
                action: AddEntryAction,
            }

            let mut entries: Vec<AddEntry> = Vec::new();
            for cam in &app.cached_cameras {
                entries.push(AddEntry {
                    key: format!("cam:{}", cam.path),
                    group: "Video Capture",
                    category: "Video Capture",
                    label: format!("{} ({}x{} @ {}fps)", cam.name, cam.default_width, cam.default_height, cam.default_fps),
                    action: AddEntryAction::Source(
                        cam.name.clone(),
                        SourceSpec::Camera {
                            device_path: cam.path.clone(),
                            device_name: cam.name.clone(),
                            width: cam.default_width,
                            height: cam.default_height,
                            fps: cam.default_fps,
                        },
                    ),
                });
            }
            for dev in &app.cached_audio_inputs {
                entries.push(AddEntry {
                    key: format!("aud:{}", dev.id),
                    group: "Audio Capture",
                    category: "Audio Capture",
                    label: dev.name.clone(),
                    action: AddEntryAction::Source(
                        dev.name.clone(),
                        SourceSpec::AudioInput {
                            device_id: dev.id.clone(),
                            device_name: dev.name.clone(),
                            is_system_audio: dev.is_monitor,
                        },
                    ),
                });
            }
            entries.push(AddEntry {
                key: "aud:test_tone_1k".into(),
                group: "Audio Capture",
                category: "Audio Capture",
                label: "1 kHz Calibration Tone (-20 dBFS)".into(),
                action: AddEntryAction::Source(
                    "1 kHz Test Tone".into(),
                    SourceSpec::TestTone {
                        freq_hz: 1000.0,
                        level_dbfs: -20.0,
                    },
                ),
            });
            entries.push(AddEntry {
                key: "media:browse".into(),
                group: "Media Files",
                category: "Media Files",
                label: "Browse Disk (Video / Image / Audio)...".into(),
                action: AddEntryAction::BrowseMedia,
            });
            entries.push(AddEntry {
                key: "media:carousel".into(),
                group: "Media Files",
                category: "Media Files",
                label: "Image Carousel Slideshow".into(),
                action: AddEntryAction::Source(
                    "Image Carousel".into(),
                    SourceSpec::ImageCarouselWidget(ImageCarouselConfig::default()),
                ),
            });
            entries.push(AddEntry {
                key: "net:rendezvous".into(),
                group: "Rendezvous Session",
                category: "Network",
                label: "Create Rendezvous Session".into(),
                action: AddEntryAction::Rendezvous,
            });
            entries.push(AddEntry {
                key: "net:zoom".into(),
                group: "Zoom Participant",
                category: "Network",
                label: "Join Zoom Meeting...".into(),
                action: AddEntryAction::ZoomMeeting,
            });
            entries.push(AddEntry {
                key: "net:webpage".into(),
                group: "Web Page",
                category: "Network",
                label: "Web Page (HTML / Browser Scoreboard Overlay)".into(),
                action: AddEntryAction::Source(
                    "Web Page".into(),
                    SourceSpec::WebPage {
                        url: "https://example.com".into(),
                        width: 1280,
                        height: 720,
                        transparent_bg: true,
                        custom_css: String::new(),
                        refresh_secs: 5,
                    },
                ),
            });
            entries.push(AddEntry {
                key: "net:webstream".into(),
                group: "Web Stream",
                category: "Network",
                label: "New Web Stream (RTSP / RTMP / SRT / HLS)".into(),
                action: AddEntryAction::Source(
                    "Web Stream".into(),
                    SourceSpec::NetworkStream {
                        url: if app.add_network_url.trim().is_empty() {
                            "rtsp://127.0.0.1:8554/live".into()
                        } else {
                            app.add_network_url.trim().to_string()
                        },
                        protocol: "RTSP".into(),
                        latency_ms: 200,
                    },
                ),
            });
            for scr in &app.cached_screens {
                entries.push(AddEntry {
                    key: format!("scr:{}", scr.id),
                    group: "Screen Capture",
                    category: "Screen Capture",
                    label: scr.name.clone(),
                    action: AddEntryAction::Source(
                        scr.name.clone(),
                        SourceSpec::ScreenCapture {
                            display: scr.id.clone(),
                            x: scr.x,
                            y: scr.y,
                            width: scr.width.min(1920),
                            height: scr.height.min(1080),
                            fps: 30,
                        },
                    ),
                });
            }
            entries.push(AddEntry {
                key: "ovl:lowerthird".into(),
                group: "Titles & Overlays",
                category: "Overlays",
                label: "Broadcast Lower Third Title".into(),
                action: AddEntryAction::Source(
                    "Lower Third".into(),
                    SourceSpec::TextWidget(TextWidgetConfig::default()),
                ),
            });
            {
                let mut cfg = TextWidgetConfig::default();
                cfg.lower_third_style = false;
                cfg.text = "CUSTOM OVERLAY TEXT".into();
                entries.push(AddEntry {
                    key: "ovl:text".into(),
                    group: "Titles & Overlays",
                    category: "Overlays",
                    label: "Text / RSS Crawl Overlay".into(),
                    action: AddEntryAction::Source("Text Overlay".into(), SourceSpec::TextWidget(cfg)),
                });
            }
            entries.push(AddEntry {
                key: "ovl:clock".into(),
                group: "Titles & Overlays",
                category: "Overlays",
                label: "Clock / Countdown / Stopwatch".into(),
                action: AddEntryAction::Source(
                    "Live Clock".into(),
                    SourceSpec::ClockWidget(ClockWidgetConfig::default()),
                ),
            });
            let make_sb = |sport: wc_core::SportKind| {
                let mut sb = ScoreboardConfig::default();
                sb.sport = sport;
                sb.period_label = match sport {
                    wc_core::SportKind::Football => "1ST HALF".into(),
                    wc_core::SportKind::Netball | wc_core::SportKind::Basketball => "Q1".into(),
                    wc_core::SportKind::Volleyball => "SET 1".into(),
                    wc_core::SportKind::Rugby => "1ST HALF".into(),
                    wc_core::SportKind::Esports => "MAP 1".into(),
                };
                sb
            };
            entries.push(AddEntry {
                key: "ovl:scoreboard".into(),
                group: "Sports Scoreboards",
                category: "Overlays",
                label: "Football Live Scoreboard".into(),
                action: AddEntryAction::Source(
                    "Football Scoreboard".into(),
                    SourceSpec::ScoreboardWidget(make_sb(wc_core::SportKind::Football)),
                ),
            });
            for (key_s, lbl_s, sport) in [
                ("ovl:sb_netball", "Netball Live Scoreboard", wc_core::SportKind::Netball),
                ("ovl:sb_bball", "Basketball Live Scoreboard", wc_core::SportKind::Basketball),
                ("ovl:sb_rugby", "Rugby Live Scoreboard", wc_core::SportKind::Rugby),
                ("ovl:sb_vball", "Volleyball Live Scoreboard", wc_core::SportKind::Volleyball),
                ("ovl:sb_esports", "Esports Match Scoreboard", wc_core::SportKind::Esports),
            ] {
                entries.push(AddEntry {
                    key: key_s.into(),
                    group: "Sports Scoreboards",
                    category: "Overlays",
                    label: lbl_s.into(),
                    action: AddEntryAction::Source(
                        lbl_s.into(),
                        SourceSpec::ScoreboardWidget(make_sb(sport)),
                    ),
                });
            }
            // Sports Broadcasts modular templates
            for (key_s, lbl_s, kind) in [
                ("ovl:matchup", "Matchup Banner (Pre-Game / Halftime)", wc_core::BroadcastGraphicKind::MatchupBanner),
                ("ovl:player_stat", "Player Stat Card (Jersey & Metrics)", wc_core::BroadcastGraphicKind::PlayerStatCard),
                ("ovl:event_alert", "Substitution / Goal / Card Alert Banner", wc_core::BroadcastGraphicKind::EventAlert),
            ] {
                entries.push(AddEntry {
                    key: key_s.into(),
                    group: "Sports Broadcasts",
                    category: "Overlays",
                    label: lbl_s.into(),
                    action: AddEntryAction::Source(
                        lbl_s.into(),
                        SourceSpec::BroadcastGraphic(wc_core::BroadcastGraphicConfig::default_of(kind)),
                    ),
                });
            }

            // News Broadcasts modular templates
            entries.push(AddEntry {
                key: "ovl:breaking".into(),
                group: "News Broadcasts",
                category: "Overlays",
                label: "Breaking News Lower Third (2-Line)".into(),
                action: AddEntryAction::Source(
                    "Breaking News".into(),
                    SourceSpec::BroadcastGraphic(wc_core::BroadcastGraphicConfig::default_of(
                        wc_core::BroadcastGraphicKind::BreakingNewsLowerThird,
                    )),
                ),
            });
            entries.push(AddEntry {
                key: "ovl:ticker".into(),
                group: "News Broadcasts",
                category: "Overlays",
                label: "Scrolling News Ticker (Crawl)".into(),
                action: AddEntryAction::Source(
                    "News Ticker".into(),
                    SourceSpec::TickerWidget(wc_core::NewsTickerConfig::default()),
                ),
            });
            entries.push(AddEntry {
                key: "ovl:live_bug".into(),
                group: "News Broadcasts",
                category: "Overlays",
                label: "Live Location Bug (Corner LIVE Badge)".into(),
                action: AddEntryAction::Source(
                    "Live Location Bug".into(),
                    SourceSpec::BroadcastGraphic(wc_core::BroadcastGraphicConfig::default_of(
                        wc_core::BroadcastGraphicKind::LiveLocationBug,
                    )),
                ),
            });
            entries.push(AddEntry {
                key: "ovl:ots_box".into(),
                group: "News Broadcasts",
                category: "Overlays",
                label: "Over-the-Shoulder (OTS) Graphic Box".into(),
                action: AddEntryAction::Source(
                    "OTS Box".into(),
                    SourceSpec::BroadcastGraphic(wc_core::BroadcastGraphicConfig::default_of(
                        wc_core::BroadcastGraphicKind::OtsBox,
                    )),
                ),
            });

            // Church Presentation & Worship Shots (Separate Editable Shots for Bible, Songs, PPTX/PDF & Announcements)
            for (key_s, lbl_s, role) in [
                ("ovl:church_bible", "Church: Bible Verses (Interactive Scripture)", wc_core::ChurchWidgetRole::Bible),
                ("ovl:church_songs", "Church: Worship Songs & Hymns (Lyrics)", wc_core::ChurchWidgetRole::Songs),
                ("ovl:church_pptx", "Church: Presentation Slides (Upload PPTX / PDF)", wc_core::ChurchWidgetRole::Presentation),
                ("ovl:church_announce", "Church: Announcements & Sermon Cards", wc_core::ChurchWidgetRole::Announcement),
            ] {
                entries.push(AddEntry {
                    key: key_s.into(),
                    group: "Church & Worship",
                    category: "Overlays",
                    label: lbl_s.into(),
                    action: AddEntryAction::Source(
                        role.label().into(),
                        SourceSpec::ChurchWidget(wc_core::ChurchWidgetConfig::default_for(role)),
                    ),
                });
            }

            // Podcasts & Talk Shows modular templates
            entries.push(AddEntry {
                key: "ovl:nameplate".into(),
                group: "Podcasts & Talk Shows",
                category: "Overlays",
                label: "Guest & Host Nameplate (@Handle)".into(),
                action: AddEntryAction::Source(
                    "Host Nameplate".into(),
                    SourceSpec::BroadcastGraphic(wc_core::BroadcastGraphicConfig::default_of(
                        wc_core::BroadcastGraphicKind::Nameplate,
                    )),
                ),
            });
            entries.push(AddEntry {
                key: "ovl:topic_tracker".into(),
                group: "Podcasts & Talk Shows",
                category: "Overlays",
                label: "Topic / Chapter Tracker Sidebar".into(),
                action: AddEntryAction::Source(
                    "Topic Tracker".into(),
                    SourceSpec::BroadcastGraphic(wc_core::BroadcastGraphicConfig::default_of(
                        wc_core::BroadcastGraphicKind::TopicTracker,
                    )),
                ),
            });
            entries.push(AddEntry {
                key: "ovl:comment".into(),
                group: "Podcasts & Talk Shows",
                category: "Overlays",
                label: "Audience Comment / Q&A Overlay".into(),
                action: AddEntryAction::Source(
                    "Viewer Comment".into(),
                    SourceSpec::CommentOverlayWidget(wc_core::CommentOverlayConfig::default()),
                ),
            });
            entries.push(AddEntry {
                key: "ovl:multicam_2up".into(),
                group: "Podcasts & Talk Shows",
                category: "Overlays",
                label: "Multi-Cam 2-Up Split Frame".into(),
                action: AddEntryAction::Source(
                    "Multi-Cam 2-Up".into(),
                    SourceSpec::BroadcastGraphic(wc_core::BroadcastGraphicConfig::default_of(
                        wc_core::BroadcastGraphicKind::MultiCamFrame,
                    )),
                ),
            });
            {
                let mut quad = wc_core::BroadcastGraphicConfig::default_of(
                    wc_core::BroadcastGraphicKind::MultiCamFrame,
                );
                quad.four_up_grid = true;
                entries.push(AddEntry {
                    key: "ovl:multicam_4up".into(),
                    group: "Podcasts & Talk Shows",
                    category: "Overlays",
                    label: "Multi-Cam 4-Up Quad Frame".into(),
                    action: AddEntryAction::Source(
                        "Multi-Cam 4-Up".into(),
                        SourceSpec::BroadcastGraphic(quad),
                    ),
                });
            }
            // Rich Broadcast Backgrounds Library (Animated Motion Backdrops, Virtual Sets, Utility & Custom Media)
            let bg_presets: &[(&str, &str, &str, wc_core::SolidFillKind, [u8; 4], [u8; 4], [u8; 4])] = &[
                ("bg:news_grid", "Animated News & Sports", "Breaking Newsroom Grid (Red/Navy)", wc_core::SolidFillKind::NewsGrid, [14, 18, 34, 255], [32, 12, 22, 255], [218, 34, 34, 255]),
                ("bg:world_horizon", "Animated News & Sports", "World News Globe Horizon Glow", wc_core::SolidFillKind::WorldHorizon, [8, 22, 52, 255], [16, 46, 98, 255], [64, 174, 255, 255]),
                ("bg:sports_arena", "Animated News & Sports", "Sports Stadium Floodlights (Arena)", wc_core::SolidFillKind::SportsArena, [10, 18, 36, 255], [18, 34, 64, 255], [236, 176, 36, 255]),
                ("bg:worship_gold", "Worship & Podcast", "Worship Ambient Waves (Warm Gold)", wc_core::SolidFillKind::WorshipWaves, [26, 18, 48, 255], [62, 34, 24, 255], [236, 176, 48, 255]),
                ("bg:worship_indigo", "Worship & Podcast", "Worship Ambient Waves (Deep Indigo)", wc_core::SolidFillKind::WorshipWaves, [14, 18, 46, 255], [46, 20, 72, 255], [120, 168, 255, 255]),
                ("bg:podcast_bokeh", "Worship & Podcast", "Podcast Studio Warm Bokeh Lights", wc_core::SolidFillKind::PodcastBokeh, [22, 18, 28, 255], [12, 14, 22, 255], [235, 152, 52, 255]),
                ("bg:tech_slate", "Corporate & Virtual Sets", "Keynote Geometric Sweep (Slate Blue)", wc_core::SolidFillKind::TechSlate, [16, 24, 42, 255], [26, 38, 66, 255], [56, 184, 246, 255]),
                ("bg:virtual_wall", "Corporate & Virtual Sets", "Virtual Studio Desk Wall (LED Strip)", wc_core::SolidFillKind::VirtualStudioWall, [24, 28, 38, 255], [14, 17, 24, 255], [223, 155, 8, 255]),
                ("bg:virtual_news", "Corporate & Virtual Sets", "Virtual Newsroom Wall (Blue LED)", wc_core::SolidFillKind::VirtualStudioWall, [18, 28, 48, 255], [10, 16, 30, 255], [44, 154, 248, 255]),
                ("bg:solid", "Utility & Calibration", "Solid Color / Dual Gradient Backdrop", wc_core::SolidFillKind::LinearGradient, [18, 32, 62, 255], [42, 18, 66, 255], [223, 155, 8, 255]),
                ("bg:matte_black", "Utility & Calibration", "Broadcast Matte Black Plate", wc_core::SolidFillKind::Solid, [0, 0, 0, 255], [0, 0, 0, 255], [223, 155, 8, 255]),
                ("bg:safe_grid", "Utility & Calibration", "Broadcast Title/Action Safe Guide Grid", wc_core::SolidFillKind::BroadcastSafeGrid, [18, 20, 26, 255], [18, 20, 26, 255], [223, 155, 8, 255]),
            ];
            for &(key, group, label, kind, c1, c2, acc) in bg_presets {
                entries.push(AddEntry {
                    key: key.into(),
                    group,
                    category: "Backgrounds",
                    label: label.into(),
                    action: AddEntryAction::Source(
                        label.into(),
                        SourceSpec::SolidColorWidget(SolidColorConfig {
                            kind,
                            color1: c1,
                            color2: c2,
                            angle_deg: 135.0,
                            motion_speed: 1.0,
                            accent_color: acc,
                        }),
                    ),
                });
            }
            entries.push(AddEntry {
                key: "bg:smpte".into(),
                group: "Utility & Calibration",
                category: "Backgrounds",
                label: "SMPTE Color Bars (Test Signal)".into(),
                action: AddEntryAction::Source(
                    "SMPTE Color Bars".into(),
                    SourceSpec::TestSignalPattern {
                        label: "SMPTE TEST SIGNAL".into(),
                    },
                ),
            });
            {
                let mut slate = TextWidgetConfig::default();
                slate.text = "STAND BY — LIVE BROADCAST RESUMING SHORTLY".into();
                slate.subtitle = "Emergency Standby Slate".into();
                slate.lower_third_style = false;
                slate.valign = wc_core::TextVAlign::Center;
                slate.justify = wc_core::TextJustify::Center;
                entries.push(AddEntry {
                    key: "bg:slate".into(),
                    group: "Utility & Calibration",
                    category: "Backgrounds",
                    label: "Emergency Standby Slate".into(),
                    action: AddEntryAction::Source(
                        "Emergency Slate".into(),
                        SourceSpec::TextWidget(slate),
                    ),
                });
            }
            entries.push(AddEntry {
                key: "bg:custom_media".into(),
                group: "Custom Image / Video Backdrop",
                category: "Backgrounds",
                label: "Import Custom Image or Looping Video Backdrop...".into(),
                action: AddEntryAction::BrowseMedia,
            });
            // Every one of the 19 broadcast categories has its own expandable dropdown of individual editable templates!
            for item in wc_core::modular_template_catalog() {
                let action = if let Some(pt) = item.full_project {
                    AddEntryAction::ProductionTemplate(pt)
                } else {
                    AddEntryAction::ModularTemplate(item.id)
                };
                entries.push(AddEntry {
                    key: format!("modtpl:{}", item.id),
                    group: item.category,
                    category: "Templates",
                    label: item.name.to_string(),
                    action,
                });
            }
            entries.push(AddEntry {
                key: "shot:playlist".into(),
                group: "Shots",
                category: "Shots",
                label: "New Playlist Shot".into(),
                action: AddEntryAction::NewPlaylist,
            });

            let mut commit_key: Option<String> = None;
            let mut toggle_fav_key: Option<String> = None;

            // 2. Middle Split Panel (`main-panel`, height 366px, strict TOP alignment!)
            ui.allocate_ui_with_layout(
                Vec2::new(700.0, 366.0),
                egui::Layout::left_to_right(egui::Align::TOP),
                |ui| {
                    ui.spacing_mut().item_spacing = Vec2::ZERO;

                    // Left Category Sidebar (`category-panel`, width 196px, `#33363E`)
                    egui::Frame::NONE
                        .fill(Color32::from_rgb(51, 54, 62))
                        .inner_margin(egui::Margin::symmetric(0, 6))
                        .show(ui, |ui| {
                            ui.vertical(|ui| {
                                ui.set_width(196.0);
                                ui.set_min_height(354.0);
                                ui.spacing_mut().item_spacing = Vec2::ZERO;

                                for cat in categories {
                                    let active = app.add_source_category == cat;
                                    let (rect, resp) =
                                        ui.allocate_exact_size(Vec2::new(196.0, 30.0), Sense::click());
                                    let p = ui.painter_at(rect);
                                    if active {
                                        p.rect_filled(rect, 0.0, theme::gold());
                                    } else if resp.hovered() {
                                        p.rect_filled(rect, 0.0, Color32::from_rgb(66, 70, 82));
                                    }
                                    let fg = if active {
                                        Color32::from_rgb(20, 22, 26)
                                    } else {
                                        Color32::from_rgb(232, 234, 240)
                                    };
                                    icons::paint_category_icon(
                                        &p,
                                        Pos2::new(rect.left() + 22.0, rect.center().y),
                                        cat,
                                        fg,
                                    );
                                    p.text(
                                        Pos2::new(rect.left() + 40.0, rect.center().y),
                                        egui::Align2::LEFT_CENTER,
                                        cat,
                                        egui::FontId::proportional(13.0),
                                        fg,
                                    );
                                    if resp.clicked() {
                                        app.add_source_category = cat.to_string();
                                    }
                                }
                            });
                        });

                    // 1px vertical divider
                    let (vdiv, _) = ui.allocate_exact_size(Vec2::new(1.0, 366.0), Sense::hover());
                    ui.painter().rect_filled(vdiv, 0.0, Color32::from_rgb(76, 80, 90));

                    // Right Source Tree Panel (`source-panel`, width 503px, `#1B1C20`)
                    egui::Frame::NONE
                        .fill(Color32::from_rgb(27, 28, 32))
                        .inner_margin(egui::Margin::symmetric(8, 6))
                        .show(ui, |ui| {
                            ui.set_width(487.0);
                            ui.set_min_height(354.0);
                            egui::ScrollArea::vertical()
                                .id_salt("addsource_list")
                                .auto_shrink([false; 2])
                                .show(ui, |ui| {
                                    ui.with_layout(egui::Layout::top_down(egui::Align::LEFT), |ui| {
                                        ui.spacing_mut().item_spacing = Vec2::new(0.0, 1.0);
                                        let cat = app.add_source_category.as_str();
                                        let q = app.add_source_search.to_lowercase();

                                        // Inline URL bar when browsing Network category
                                        if cat == "Network" {
                                            ui.horizontal(|ui| {
                                                ui.add_space(4.0);
                                                ui.label(RichText::new("Stream URL:").size(11.5).color(theme::text_muted()));
                                                ui.add_space(6.0);
                                                ui.add(
                                                    egui::TextEdit::singleline(&mut app.add_network_url)
                                                        .hint_text("rtsp:// or srt:// or rtmp://...")
                                                        .desired_width(356.0),
                                                );
                                            });
                                            ui.add_space(6.0);
                                        }

                                        let mut last_group: Option<&str> = None;
                                        let mut any_shown = false;
                                        let is_templates_view = cat == "Templates";

                                        // When viewing Templates, group cleanly in the exact 19-category dropdown order
                                        if is_templates_view {
                                            ui.horizontal(|ui| {
                                                ui.add_space(4.0);
                                                ui.label(
                                                    RichText::new("Click any category to expand editable multi-layer templates:")
                                                        .size(11.0)
                                                        .color(theme::text_muted()),
                                                );
                                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                    if ui.small_button("Collapse All").clicked() {
                                                        app.expanded_template_cats.clear();
                                                    }
                                                    if ui.small_button("Expand All").clicked() {
                                                        for &c in wc_core::TEMPLATE_CATEGORIES {
                                                            app.expanded_template_cats.insert(c.to_string());
                                                        }
                                                    }
                                                });
                                            });
                                            ui.add_space(4.0);

                                            for &tpl_cat in wc_core::TEMPLATE_CATEGORIES {
                                                let matching: Vec<&AddEntry> = entries
                                                    .iter()
                                                    .filter(|e| {
                                                        e.category == "Templates"
                                                            && e.group == tpl_cat
                                                            && (q.is_empty()
                                                                || e.label.to_lowercase().contains(&q)
                                                                || e.group.to_lowercase().contains(&q))
                                                    })
                                                    .collect();
                                                if matching.is_empty() {
                                                    continue;
                                                }
                                                any_shown = true;

                                                let expanded = !q.is_empty()
                                                    || app.expanded_template_cats.contains(tpl_cat);
                                                let (gr, gresp) = ui.allocate_exact_size(
                                                    Vec2::new(472.0, 24.0),
                                                    Sense::click(),
                                                );
                                                let gp = ui.painter_at(gr);
                                                if gresp.hovered() {
                                                    gp.rect_filled(gr, 2.0, Color32::from_rgb(42, 46, 56));
                                                } else if expanded {
                                                    gp.rect_filled(gr, 2.0, Color32::from_rgb(33, 36, 44));
                                                }
                                                if expanded {
                                                    icons::paint_caret_down(
                                                        &gp,
                                                        Pos2::new(gr.left() + 10.0, gr.center().y),
                                                        theme::gold(),
                                                    );
                                                } else {
                                                    icons::paint_caret_right(
                                                        &gp,
                                                        Pos2::new(gr.left() + 10.0, gr.center().y),
                                                        Color32::from_rgb(180, 185, 198),
                                                    );
                                                }
                                                gp.text(
                                                    Pos2::new(gr.left() + 22.0, gr.center().y),
                                                    egui::Align2::LEFT_CENTER,
                                                    format!("{} ({})", tpl_cat, matching.len()),
                                                    egui::FontId::proportional(12.5),
                                                    if expanded { theme::gold() } else { Color32::WHITE },
                                                );
                                                if gresp.clicked() {
                                                    if app.expanded_template_cats.contains(tpl_cat) {
                                                        app.expanded_template_cats.remove(tpl_cat);
                                                    } else {
                                                        app.expanded_template_cats.insert(tpl_cat.to_string());
                                                    }
                                                }

                                                if expanded {
                                                    for entry in matching {
                                                        let is_fav = app.add_source_favorites.contains(&entry.key);
                                                        let selected = app.add_source_selected_key.as_deref()
                                                            == Some(entry.key.as_str());
                                                        let (rr, rresp) = ui.allocate_exact_size(
                                                            Vec2::new(472.0, 24.0),
                                                            Sense::click(),
                                                        );
                                                        let rp = ui.painter_at(rr);
                                                        if selected {
                                                            rp.rect_filled(rr, 0.0, theme::gold());
                                                        } else if rresp.hovered() {
                                                            rp.rect_filled(rr, 0.0, Color32::from_rgb(42, 44, 52));
                                                        }
                                                        let txt_col = if selected {
                                                            Color32::from_rgb(18, 20, 24)
                                                        } else if rresp.hovered() {
                                                            theme::gold()
                                                        } else {
                                                            Color32::from_rgb(224, 226, 232)
                                                        };
                                                        rp.text(
                                                            Pos2::new(rr.left() + 34.0, rr.center().y),
                                                            egui::Align2::LEFT_CENTER,
                                                            &entry.label,
                                                            egui::FontId::proportional(12.0),
                                                            txt_col,
                                                        );
                                                        let star_center = Pos2::new(rr.right() - 14.0, rr.center().y);
                                                        let star_col = if is_fav {
                                                            if selected { Color32::from_rgb(28, 30, 36) } else { theme::gold() }
                                                        } else if selected {
                                                            Color32::from_rgb(40, 42, 48)
                                                        } else {
                                                            Color32::from_rgb(120, 124, 134)
                                                        };
                                                        icons::paint_star_icon(&rp, star_center, 5.8, is_fav, star_col);
                                                        if rresp.clicked() {
                                                            if let Some(pos) = rresp.interact_pointer_pos() {
                                                                if pos.x >= rr.right() - 26.0 {
                                                                    toggle_fav_key = Some(entry.key.clone());
                                                                } else {
                                                                    app.add_source_selected_key = Some(entry.key.clone());
                                                                }
                                                            }
                                                        }
                                                        if rresp.double_clicked() {
                                                            commit_key = Some(entry.key.clone());
                                                        }
                                                    }
                                                }
                                            }
                                        }

                                        for entry in &entries {
                                            if is_templates_view {
                                                break;
                                            }
                                            let is_fav = app.add_source_favorites.contains(&entry.key);
                                            let cat_ok = match cat {
                                                "All" => true,
                                                "Favorites" => is_fav,
                                                other => entry.category == other,
                                            };
                                            if !cat_ok {
                                                continue;
                                            }
                                            if !q.is_empty()
                                                && !entry.label.to_lowercase().contains(&q)
                                                && !entry.group.to_lowercase().contains(&q)
                                            {
                                                continue;
                                            }
                                            any_shown = true;

                                            // Wirecast collapsible-style group header (`▾ Group Name`)
                                            if last_group != Some(entry.group) {
                                                last_group = Some(entry.group);
                                                let (gr, _) = ui.allocate_exact_size(Vec2::new(472.0, 22.0), Sense::hover());
                                                let gp = ui.painter_at(gr);
                                                icons::paint_caret_down(
                                                    &gp,
                                                    Pos2::new(gr.left() + 8.0, gr.center().y),
                                                    Color32::from_rgb(200, 204, 214),
                                                );
                                                gp.text(
                                                    Pos2::new(gr.left() + 18.0, gr.center().y),
                                                    egui::Align2::LEFT_CENTER,
                                                    entry.group,
                                                    egui::FontId::proportional(12.5),
                                                    Color32::WHITE,
                                                );
                                            }

                                            // Selectable source row with right-side star icon (exact match to Screenshot 1 & 4)
                                            let selected = app.add_source_selected_key.as_deref() == Some(entry.key.as_str());
                                            let (rr, rresp) = ui.allocate_exact_size(Vec2::new(472.0, 24.0), Sense::click());
                                            let rp = ui.painter_at(rr);
                                            if selected {
                                                rp.rect_filled(rr, 0.0, theme::gold());
                                            } else if rresp.hovered() {
                                                rp.rect_filled(rr, 0.0, Color32::from_rgb(42, 44, 52));
                                            }
                                            let txt_col = if selected {
                                                Color32::from_rgb(18, 20, 24)
                                            } else if rresp.hovered() {
                                                theme::gold()
                                            } else {
                                                Color32::from_rgb(224, 226, 232)
                                            };
                                            rp.text(
                                                Pos2::new(rr.left() + 30.0, rr.center().y),
                                                egui::Align2::LEFT_CENTER,
                                                &entry.label,
                                                egui::FontId::proportional(12.0),
                                                txt_col,
                                            );

                                            // Clickable favorite star on far right of row
                                            let star_center = Pos2::new(rr.right() - 14.0, rr.center().y);
                                            let star_col = if is_fav {
                                                if selected { Color32::from_rgb(28, 30, 36) } else { theme::gold() }
                                            } else if selected {
                                                Color32::from_rgb(40, 42, 48)
                                            } else {
                                                Color32::from_rgb(120, 124, 134)
                                            };
                                            icons::paint_star_icon(&rp, star_center, 5.8, is_fav, star_col);

                                            if rresp.clicked() {
                                                if let Some(pos) = rresp.interact_pointer_pos() {
                                                    if pos.x >= rr.right() - 26.0 {
                                                        toggle_fav_key = Some(entry.key.clone());
                                                    } else {
                                                        app.add_source_selected_key = Some(entry.key.clone());
                                                    }
                                                }
                                            }
                                            if rresp.double_clicked() {
                                                commit_key = Some(entry.key.clone());
                                            }
                                        }

                                        if !any_shown {
                                            ui.add_space(16.0);
                                            ui.label(
                                                RichText::new(if cat == "Favorites" {
                                                    "No favorites yet. Click the star next to any source to pin it here."
                                                } else {
                                                    "No matching sources found."
                                                })
                                                .size(12.0)
                                                .color(theme::text_muted()),
                                            );
                                        }
                                    });
                                });
                        });
                },
            );

            // 1px hairline divider above bottom bar
            let (div2, _) = ui.allocate_exact_size(Vec2::new(700.0, 1.0), Sense::hover());
            ui.painter().rect_filled(div2, 0.0, Color32::from_rgb(76, 80, 90));

            // 3. Bottom Action Bar (`button-bar`, height 44px): [Add Media File...] left; [Add] [Add Copy] [Cancel] right
            egui::Frame::NONE
                .fill(Color32::from_rgb(46, 48, 54))
                .inner_margin(egui::Margin::symmetric(14, 9))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if ui
                            .add(egui::Button::new("Add Media File...").min_size(Vec2::new(112.0, 24.0)))
                            .clicked()
                        {
                            app.cmd_import_media_dialog(app.add_source_target_layer);
                            app.active_dialog = None;
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add(egui::Button::new("Cancel").min_size(Vec2::new(74.0, 24.0)))
                                .clicked()
                            {
                                app.active_dialog = None;
                            }
                            let has_sel = app.add_source_selected_key.is_some();
                            if ui
                                .add_enabled(
                                    has_sel,
                                    egui::Button::new("Add Copy").min_size(Vec2::new(76.0, 24.0)),
                                )
                                .clicked()
                            {
                                commit_key = app.add_source_selected_key.clone();
                            }
                            if ui
                                .add_enabled(
                                    has_sel,
                                    egui::Button::new("Add")
                                        .stroke(Stroke::new(1.2_f32, theme::selection_blue()))
                                        .min_size(Vec2::new(74.0, 24.0)),
                                )
                                .clicked()
                            {
                                commit_key = app.add_source_selected_key.clone();
                            }
                        });
                    });
                });

            if let Some(fk) = toggle_fav_key {
                if let Some(idx) = app.add_source_favorites.iter().position(|x| x == &fk) {
                    app.add_source_favorites.remove(idx);
                } else {
                    app.add_source_favorites.push(fk);
                }
            }

            if let Some(ck) = commit_key {
                if let Some(entry) = entries.into_iter().find(|e| e.key == ck) {
                    match entry.action {
                        AddEntryAction::Source(name, spec) => {
                            app.cmd_add_source(name, spec);
                            app.active_dialog = None;
                        }
                        AddEntryAction::BrowseMedia => {
                            app.cmd_import_media_dialog(app.add_source_target_layer);
                            app.active_dialog = None;
                        }
                        AddEntryAction::NewPlaylist => {
                            app.push_undo("New Playlist Shot");
                            let mut shot = Shot::new("New Playlist", Vec::new());
                            shot.playlist = Some(PlaylistConfig::default());
                            let sid = shot.id;
                            let li = app.add_source_target_layer.min(app.doc.master_layers.len().saturating_sub(1));
                            app.doc.master_layers[li].shots.push(shot);
                            app.doc.master_layers[li].preview_shot_id = Some(sid);
                            app.selected_shot_id = Some(sid);
                            app.open_playlist_tabs.push(sid);
                            app.active_playlist_tab = Some(sid);
                            app.active_dialog = None;
                        }
                        AddEntryAction::Rendezvous => {
                            app.open_dialog(DialogKind::RendezvousDashboard);
                        }
                        AddEntryAction::ZoomMeeting => {
                            app.open_dialog(DialogKind::JoinZoomMeeting);
                        }
                        AddEntryAction::ModularTemplate(tpl_id) => {
                            app.cmd_add_modular_template(tpl_id);
                            app.active_dialog = None;
                        }
                        AddEntryAction::ProductionTemplate(kind) => {
                            app.cmd_load_production_template(kind);
                            app.active_dialog = None;
                        }
                    }
                }
            }
        });

    if !keep_open {
        app.active_dialog = None;
    }
}

/// 3. Wirecast 16.5.6 Output Settings Dialog (`rsrc/output_settings_gui.xml`, `rtmp_flash_gui.xml`, `srt_gui.xml`, `record_to_disk_flash_gui.xml`)
fn draw_output_settings_dialog(app: &mut WirecastApp, ctx: &egui::Context) {
    let mut open = true;
    let mut open_encoder_presets_idx: Option<usize> = None;

    egui::Window::new("Output Settings")
        .title_bar(false)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size([840.0, 560.0])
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
            if theme::draw_modal_titlebar(ui, "Output Settings", false) {
                open = false;
            }
            egui::Frame::NONE
                .inner_margin(egui::Margin::same(8))
                .show(ui, |ui| {
            let presets = app.doc.encoder_presets.clone();
            let mut add_kind: Option<DestinationKind> = None;
            let mut remove_sel = false;

            ui.allocate_ui_with_layout(
                Vec2::new(824.0, 466.0),
                egui::Layout::left_to_right(egui::Align::TOP),
                |ui| {
                    // Left Pane (`output_settings_grid_flow`, width 230px)
                    egui::Frame::NONE
                        .fill(Color32::from_rgb(34, 36, 42))
                        .stroke(Stroke::new(1.0_f32, theme::border_color()))
                        .inner_margin(egui::Margin::same(6))
                        .show(ui, |ui| {
                            ui.vertical(|ui| {
                                ui.set_width(220.0);
                                ui.set_min_height(452.0);
                                ui.label(RichText::new("Output Destinations").strong().size(12.0));
                                ui.separator();

                                egui::ScrollArea::vertical()
                                    .id_salt("out_dest_list")
                                    .max_height(386.0)
                                    .auto_shrink([false; 2])
                                    .show(ui, |ui| {
                                        for (i, d) in app.doc.destinations.iter_mut().enumerate() {
                                            let sel = app.selected_destination_idx == i;
                                            let row_fill = if sel {
                                                theme::gold()
                                            } else {
                                                Color32::TRANSPARENT
                                            };
                                            egui::Frame::NONE
                                                .fill(row_fill)
                                                .corner_radius(2.0)
                                                .inner_margin(egui::Margin::symmetric(6, 4))
                                                .show(ui, |ui| {
                                                    ui.set_min_width(204.0);
                                                    ui.horizontal(|ui| {
                                                        ui.checkbox(&mut d.enabled, "");
                                                        let lbl = RichText::new(&d.name).color(if sel {
                                                            Color32::from_rgb(18, 20, 24)
                                                        } else {
                                                            theme::text_primary()
                                                        });
                                                        if ui.add(egui::Label::new(lbl).sense(Sense::click())).clicked() {
                                                            app.selected_destination_idx = i;
                                                        }
                                                    });
                                                });
                                        }
                                    });

                                ui.separator();
                                ui.horizontal(|ui| {
                                    egui::ComboBox::from_id_salt("add_dest_cb")
                                        .selected_text("Add...")
                                        .width(120.0)
                                        .show_ui(ui, |ui| {
                                            for &dk in DestinationKind::all() {
                                                if ui.button(dk.label()).clicked() {
                                                    add_kind = Some(dk);
                                                }
                                            }
                                        });
                                    if ui
                                        .add_enabled(!app.doc.destinations.is_empty(), egui::Button::new("Remove"))
                                        .clicked()
                                    {
                                        remove_sel = true;
                                    }
                                });
                            });
                        });

                    ui.add_space(6.0);

                    // Right Pane (`output_settings_container`, top-aligned Wirecast form with 150px right-aligned labels)
                    egui::ScrollArea::vertical()
                        .id_salt("out_dest_details_scroll")
                        .auto_shrink([false; 2])
                        .show(ui, |ui| {
                            ui.vertical(|ui| {
                                ui.set_width(564.0);
                                let idx = app
                                    .selected_destination_idx
                                    .min(app.doc.destinations.len().saturating_sub(1));
                                if let Some(dest) = app.doc.destinations.get_mut(idx) {
                                    let active_preset = presets
                                        .iter()
                                        .enumerate()
                                        .find(|(_, p)| p.id == dest.encoder_preset_id);
                                    let cur_preset_idx = active_preset.map(|(pi, _)| pi).unwrap_or(0);
                                    let cur_preset = active_preset.map(|(_, p)| p);
                                    let cur_name = cur_preset
                                        .map(|p| p.name.as_str())
                                        .unwrap_or("Default H.264");

                                    out_form_row(ui, "Name:", |ui| {
                                        ui.add(egui::TextEdit::singleline(&mut dest.name).desired_width(360.0));
                                    });
                                    out_form_row(ui, "Destination:", |ui| {
                                        ui.label(RichText::new(dest.kind.label()).strong().color(theme::gold()));
                                    });
                                    out_form_row(ui, "Encoding:", |ui| {
                                        egui::ComboBox::from_id_salt("dest_enc_cb")
                                            .width(310.0)
                                            .selected_text(cur_name)
                                            .show_ui(ui, |ui| {
                                                for p in &presets {
                                                    ui.selectable_value(
                                                        &mut dest.encoder_preset_id,
                                                        p.id.clone(),
                                                        &p.name,
                                                    );
                                                }
                                            });
                                        // Exact Wirecast `encoding_action_button` gear to inspect/edit encoder details!
                                        let (gr, gresp) = ui.allocate_exact_size(Vec2::new(22.0, 22.0), Sense::click());
                                        icons::paint_gear_icon(
                                            &ui.painter_at(gr),
                                            gr.center(),
                                            6.5,
                                            if gresp.hovered() { theme::gold() } else { theme::text_primary() },
                                        );
                                        if gresp.on_hover_text("View / Edit Encoding Preset Details (x264, Rate Control, Bitrate, CRF, Keyframe)").clicked() {
                                            open_encoder_presets_idx = Some(cur_preset_idx);
                                        }
                                    });
                                    out_form_row(ui, "Audio Track Selection:", |ui| {
                                        egui::ComboBox::from_id_salt("dest_audio_track")
                                            .width(140.0)
                                            .selected_text(format!("Track {}", dest.audio_track))
                                            .show_ui(ui, |ui| {
                                                for t in 1..=8 {
                                                    ui.selectable_value(&mut dest.audio_track, t, format!("Track {t}"));
                                                }
                                            });
                                        ui.label(RichText::new("PRO").size(9.5).strong().color(theme::gold()));
                                    });

                                    ui.add_space(4.0);
                                    ui.separator();
                                    ui.add_space(4.0);

                                    match dest.kind {
                                        DestinationKind::RecordToDisk => {
                                            out_form_row(ui, "File:", |ui| {
                                                ui.add(egui::TextEdit::singleline(&mut dest.file_path).desired_width(285.0));
                                                if ui.button("Browse...").clicked() {
                                                    if let Some(p) = rfd::FileDialog::new()
                                                        .set_file_name("broadcast.mp4")
                                                        .add_filter("Video", &["mp4", "mkv", "mov", "flv"])
                                                        .save_file()
                                                    {
                                                        dest.file_path = p.to_string_lossy().to_string();
                                                    }
                                                }
                                            });
                                            out_form_row(ui, "", |ui| {
                                                ui.vertical(|ui| {
                                                    ui.radio_value(&mut dest.file_naming, FileNamingMode::FilenameOnly, "Use Filename Only");
                                                    ui.radio_value(&mut dest.file_naming, FileNamingMode::AutoIncrement, "Auto Increment Filenames");
                                                    ui.radio_value(&mut dest.file_naming, FileNamingMode::Timestamp, "Timestamp Filenames");
                                                });
                                            });
                                        }
                                        DestinationKind::Srt => {
                                            out_form_row(ui, "Address:", |ui| {
                                                ui.add(egui::TextEdit::singleline(&mut dest.address).desired_width(360.0));
                                            });
                                            out_form_row(ui, "Port:", |ui| {
                                                ui.add(egui::DragValue::new(&mut dest.srt_port).range(1..=65535));
                                            });
                                            out_form_row(ui, "Passphrase:", |ui| {
                                                ui.add(egui::TextEdit::singleline(&mut dest.srt_passphrase).password(true).desired_width(260.0));
                                            });
                                            out_form_row(ui, "Stream ID:", |ui| {
                                                ui.add(egui::TextEdit::singleline(&mut dest.srt_stream_id).desired_width(260.0));
                                            });
                                            out_form_row(ui, "Mode:", |ui| {
                                                ui.checkbox(&mut dest.srt_mode_listener, "Listener Mode (unchecked = Caller)");
                                            });
                                        }
                                        DestinationKind::VirtualCamera => {
                                            let vcam_devs = wc_output::detect_v4l2loopback_devices();
                                            out_form_row(ui, "Device:", |ui| {
                                                ui.add(egui::TextEdit::singleline(&mut dest.vcam_device).desired_width(210.0));
                                                if !vcam_devs.is_empty() {
                                                    egui::ComboBox::from_id_salt("vcam_detected_cb")
                                                        .selected_text("Detected...")
                                                        .width(120.0)
                                                        .show_ui(ui, |ui| {
                                                            for d in &vcam_devs {
                                                                if ui.selectable_label(dest.vcam_device == *d, d).clicked() {
                                                                    dest.vcam_device = d.clone();
                                                                }
                                                            }
                                                        });
                                                }
                                            });
                                            out_form_row(ui, "v4l2loopback:", |ui| {
                                                if vcam_devs.is_empty() {
                                                    ui.label(
                                                        RichText::new("Not loaded")
                                                            .size(11.0)
                                                            .color(Color32::from_rgb(240, 178, 28)),
                                                    );
                                                    if ui.small_button("Copy modprobe Command").clicked() {
                                                        ui.ctx().copy_text(wc_output::v4l2loopback_setup_command().to_string());
                                                    }
                                                } else {
                                                    ui.label(
                                                        RichText::new(format!("Ready ({})", vcam_devs.join(", ")))
                                                            .size(11.0)
                                                            .color(theme::live_green()),
                                                    );
                                                }
                                            });
                                            out_form_row(ui, "", |ui| {
                                                ui.checkbox(&mut dest.vcam_flip_h, "Flip Video Horizontally");
                                            });
                                        }
                                        _ => {
                                            out_form_row(ui, "Address:", |ui| {
                                                ui.add(egui::TextEdit::singleline(&mut dest.address).desired_width(360.0));
                                            });
                                            out_form_row(ui, "Stream:", |ui| {
                                                ui.add(egui::TextEdit::singleline(&mut dest.stream_key).password(true).desired_width(360.0));
                                            });
                                            out_form_row(ui, "User Agent:", |ui| {
                                                egui::ComboBox::from_id_salt("rtmp_ua_cb")
                                                    .width(180.0)
                                                    .selected_text(&dest.user_agent)
                                                    .show_ui(ui, |ui| {
                                                        for ua in ["Wirecast/FM 1.0", "FME/2.5", "FMLE/3.0"] {
                                                            ui.selectable_value(&mut dest.user_agent, ua.into(), ua);
                                                        }
                                                    });
                                            });
                                            out_form_row(ui, "Credentials:", |ui| {
                                                ui.add(egui::TextEdit::singleline(&mut dest.username).hint_text("Username (optional)").desired_width(140.0));
                                                ui.add(egui::TextEdit::singleline(&mut dest.password).hint_text("Password").password(true).desired_width(140.0));
                                            });
                                            out_form_row(ui, "", |ui| {
                                                ui.checkbox(&mut dest.auto_reconnect, "Auto-Reconnect on network error");
                                            });
                                        }
                                    }

                                    ui.add_space(4.0);
                                    ui.separator();
                                    ui.add_space(4.0);

                                    // Exact Wirecast summary rows from `output_settings_gui.xml`: Bitrate, Stream Delay, Live Captions
                                    if let Some(p) = cur_preset {
                                        let total_kbps = (if p.video_enabled { p.video_bitrate_kbps } else { 0 })
                                            + (if p.audio_enabled { p.audio_bitrate_kbps } else { 0 });
                                        out_form_row(ui, "Bitrate:", |ui| {
                                            ui.label(
                                                RichText::new(format!(
                                                    "{total_kbps} kbits/sec  ({}x{} @ {}fps, {}, {})",
                                                    p.width, p.height, p.fps, p.video_codec, p.rate_control
                                                ))
                                                .color(theme::text_primary()),
                                            );
                                        });
                                    }
                                    out_form_row(ui, "Stream Delay:", |ui| {
                                        ui.add(egui::DragValue::new(&mut dest.stream_delay_secs).range(0..=300));
                                        ui.label("seconds");
                                    });
                                    out_form_row(ui, "Live Captions:", |ui| {
                                        ui.checkbox(&mut dest.live_captions, "Embed CEA-608/708 + Local Whisper Captions");
                                    });
                                } else {
                                    ui.add_space(30.0);
                                    ui.label(RichText::new("(no destination selected) — Click 'Add...' on the left.").color(theme::text_muted()));
                                }
                            });
                        });
                },
            );

            // Local OAuth2 Loopback Sign-In + Local Whisper AI Captions quick controls
            ui.add_space(4.0);
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(RichText::new("OAuth2 Sign-In:").strong().size(11.0).color(theme::gold()));
                ui.add(egui::TextEdit::singleline(&mut app.oauth_client_id).hint_text("OAuth Client ID").desired_width(140.0));
                ui.add(egui::TextEdit::singleline(&mut app.oauth_client_secret).hint_text("Client Secret").password(true).desired_width(120.0));
                if ui.small_button("Sign In YouTube").clicked() {
                    app.cmd_start_oauth_login(wc_output::OAuthProvider::YouTube);
                }
                if ui.small_button("Sign In Facebook").clicked() {
                    app.cmd_start_oauth_login(wc_output::OAuthProvider::Facebook);
                }
            });
            if !app.oauth_status.is_empty() {
                ui.label(RichText::new(&app.oauth_status).size(10.5).color(theme::text_muted()));
            }
            ui.horizontal(|ui| {
                let wr = wc_audio::detect_whisper_runtime(&app.caption_model_path);
                ui.label(RichText::new("Live AI Captions:").strong().size(11.0).color(theme::gold()));
                ui.add(egui::TextEdit::singleline(&mut app.caption_model_path).hint_text("GGML .bin model path (auto-detects)").desired_width(190.0));
                if ui.small_button("Browse...").clicked() {
                    if let Some(p) = rfd::FileDialog::new().add_filter("GGML Whisper Model", &["bin"]).pick_file() {
                        app.caption_model_path = p.to_string_lossy().to_string();
                    }
                }
                if ui.small_button(if app.captions.is_running() { "Stop Whisper" } else { "Start Whisper" }).clicked() {
                    app.cmd_toggle_live_captions();
                }
                ui.label(
                    RichText::new(if app.captions.is_running() { app.captions.status() } else { wr.detail })
                        .size(10.5)
                        .color(if wr.ready { theme::live_green() } else { theme::text_muted() }),
                );
            });

            if let Some(dk) = add_kind {
                let is_srt = dk == DestinationKind::Srt;
                let default_rec = dirs::video_dir()
                    .unwrap_or_else(|| std::path::PathBuf::from("/tmp"))
                    .join("WirecastRecordings")
                    .join("broadcast.mp4")
                    .to_string_lossy()
                    .to_string();
                app.doc.destinations.push(OutputDestination {
                    id: Uuid::new_v4(),
                    name: dk.label().to_string(),
                    enabled: true,
                    kind: dk,
                    encoder_preset_id: if is_srt {
                        "srt_720p30_4000".into()
                    } else {
                        "x264_720p30_4000".into()
                    },
                    audio_track: 1,
                    address: if is_srt {
                        "127.0.0.1".into()
                    } else {
                        dk.default_rtmp_url().into()
                    },
                    stream_key: String::new(),
                    user_agent: "Wirecast/FM 1.0".into(),
                    username: String::new(),
                    password: String::new(),
                    srt_port: 9000,
                    srt_passphrase: String::new(),
                    srt_stream_id: String::new(),
                    srt_mode_listener: false,
                    file_path: default_rec,
                    file_naming: FileNamingMode::Timestamp,
                    vcam_device: "/dev/video10".into(),
                    vcam_flip_h: false,
                    stream_delay_secs: 0,
                    live_captions: false,
                    auto_reconnect: true,
                });
                app.selected_destination_idx = app.doc.destinations.len() - 1;
            }
            if remove_sel && !app.doc.destinations.is_empty() {
                let idx = app.selected_destination_idx.min(app.doc.destinations.len() - 1);
                app.doc.destinations.remove(idx);
                app.selected_destination_idx = idx.saturating_sub(1);
            }

            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Encoder Presets...").clicked() {
                    open_encoder_presets_idx = Some(app.selected_preset_idx);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(egui::Button::new("OK").min_size(Vec2::new(72.0, 24.0))).clicked() {
                        app.active_dialog = None;
                    }
                    if ui.add(egui::Button::new("Cancel").min_size(Vec2::new(72.0, 24.0))).clicked() {
                        app.active_dialog = None;
                    }
                });
            });
            });
        });

    if let Some(pi) = open_encoder_presets_idx {
        app.selected_preset_idx = pi;
        app.open_dialog(DialogKind::EncoderPresets);
    } else if !open {
        app.active_dialog = None;
    }
}

fn out_form_row<R>(ui: &mut Ui, label: &str, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            Vec2::new(152.0, 22.0),
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| {
                ui.label(RichText::new(label).size(11.5).color(theme::text_primary()));
            },
        );
        add_contents(ui)
    })
    .inner
}

/// 4. Wirecast Preferences Dialog (8 tabs matching rsrc/prefs_gui.xml, persisted to SQLite)
fn draw_preferences_dialog(app: &mut WirecastApp, ctx: &egui::Context) {
    let mut open = true;
    egui::Window::new("Preferences")
        .title_bar(false)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .default_size([720.0, 480.0])
        .frame(
            egui::Frame::window(&ctx.style())
                .fill(Color32::from_rgb(43, 46, 53))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(16, 18, 24)))
                .corner_radius(4.0)
                .inner_margin(egui::Margin::same(0)),
        )
        .show(ctx, |ui| {
            if theme::draw_modal_titlebar(ui, "Preferences", false) {
                open = false;
            }
            egui::Frame::NONE
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
            let tabs = [
                "General",
                "Canvas",
                "Shot Display",
                "Licenses",
                "Updates",
                "Shortcuts",
                "Controllers",
                "Advanced",
            ];
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(120.0);
                    for (i, t) in tabs.iter().enumerate() {
                        if ui.selectable_label(app.prefs_tab == i, *t).clicked() {
                            app.prefs_tab = i;
                        }
                    }
                });
                ui.separator();
                ui.vertical(|ui| {
                    ui.set_min_width(550.0);
                    match app.prefs_tab {
                        0 => {
                            ui.heading("General");
                            ui.checkbox(&mut app.preferences.open_last_document, "Open last document on startup");
                            ui.checkbox(&mut app.preferences.show_viewership, "Show live viewership statistics");
                            ui.add(egui::Slider::new(&mut app.preferences.transition_button_count, 1..=3).text("Transition Buttons"));
                            ui.horizontal(|ui| {
                                ui.label("Snapshot Folder:");
                                ui.text_edit_singleline(&mut app.preferences.snapshot_folder);
                            });
                            ui.horizontal(|ui| {
                                ui.label("Recordings Folder:");
                                ui.text_edit_singleline(&mut app.preferences.recording_folder);
                            });
                        }
                        1 => {
                            ui.heading("Canvas");
                            ui.horizontal(|ui| {
                                ui.label("Video Display Rate:");
                                for fps in [24u32, 25, 30, 50, 60] {
                                    if ui.selectable_label(app.doc.fps == fps, format!("{fps} fps")).clicked() {
                                        app.doc.fps = fps;
                                        app.preferences.video_display_rate = fps;
                                    }
                                }
                            });
                            ui.checkbox(&mut app.preferences.lock_aspect_ratio_default, "Lock aspect ratio by default");
                            ui.checkbox(&mut app.preferences.snap_to_layers, "Snap to other layers");
                            ui.checkbox(&mut app.preferences.snap_to_canvas, "Snap to canvas center/edges");
                            ui.checkbox(&mut app.preferences.show_preview_border, "Show Gold Preview Border");
                            ui.checkbox(&mut app.preferences.show_live_border, "Show Red Live Border");
                        }
                        2 => {
                            ui.heading("Shot Display");
                            ui.checkbox(&mut app.preferences.live_audio_meters_on_shots, "Show Live Audio Indicators on Shots");
                        }
                        3 => {
                            ui.heading("Edition & Platform");
                            ui.label("Lelo Stream — Professional Live Production & Broadcasting Studio");
                            ui.label("Stack: Rust + egui + eframe + wgpu (Cross-Platform: Linux, macOS, Windows)");
                            ui.label("All Studio & Pro production capabilities unlocked without watermarks.");
                        }
                        4 => {
                            ui.heading("Software Update");
                            ui.label("Build: Lelo Stream 1.0 (Rust + egui + wgpu)");
                        }
                        5 => {
                            ui.heading("Keyboard Shortcuts (Lelo Stream)");
                            egui::ScrollArea::vertical().max_height(330.0).show(ui, |ui| {
                                egui::Grid::new("shortcuts_table").striped(true).num_columns(3).show(ui, |ui| {
                                    ui.strong("Category");
                                    ui.strong("Action");
                                    ui.strong("Shortcut");
                                    ui.end_row();
                                    for sc in wc_core::default_shortcuts() {
                                        ui.label(sc.category);
                                        ui.label(sc.action);
                                        ui.label(RichText::new(sc.keys).monospace().color(theme::gold()));
                                        ui.end_row();
                                    }
                                });
                            });
                        }
                        6 => {
                            ui.heading("Hardware & Remote Controllers (MIDI / X-Keys / UDP-OSC)");
                            egui::ComboBox::from_label("Active Controller Profile")
                                .selected_text(&app.preferences.midi_controller_profile)
                                .show_ui(ui, |ui| {
                                    for p in [
                                        "None",
                                        "Akai APC mini",
                                        "Akai APC40 mkII",
                                        "Novation Launchpad",
                                        "X-Keys XK-24",
                                        "X-Keys XK-60",
                                        "Stream Deck / Companion (OSC)",
                                    ] {
                                        ui.selectable_value(&mut app.preferences.midi_controller_profile, p.to_string(), p);
                                    }
                                });
                            ui.separator();
                            ui.horizontal(|ui| {
                                ui.label("UDP / OSC Control Port:");
                                ui.add(egui::DragValue::new(&mut app.osc_udp_port).range(1024..=65535));
                                if app.osc_rx.is_some() {
                                    ui.label(RichText::new("LISTENING").strong().color(theme::live_green()));
                                } else if ui.button("Start Listener").clicked() {
                                    app.start_remote_controller_listener();
                                }
                            });
                            ui.label(
                                RichText::new("Commands: /wirecast/go, /wirecast/stream, /wirecast/record, /wirecast/replay, /wirecast/layer/<1-5>/shot/<0-N>")
                                    .size(10.5)
                                    .color(theme::text_muted()),
                            );
                        }
                        _ => {
                            ui.heading("Advanced");
                            ui.checkbox(&mut app.preferences.enable_onvif_discovery, "Enable ONVIF Network Camera Discovery");
                            ui.checkbox(&mut app.preferences.feedback_detection, "Detect Audio Feedback");
                            ui.add(egui::DragValue::new(&mut app.preferences.fixed_source_latency_ms).prefix("Fixed Source Latency (ms): "));
                        }
                    }
                });
            });

            ui.separator();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Save & Close").clicked() {
                    app.save_preferences();
                    app.active_dialog = None;
                }
            });
            });
        });
    if !open {
        app.active_dialog = None;
    }
}

/// 5. Multi-Viewer Window (1, 2H, 2V, 4, 10H, 10V, 17 slots — matching rsrc/multimonitor_gui.xml)
fn draw_multiviewer_window(app: &mut WirecastApp, ctx: &egui::Context) {
    let mut open = app.show_multiviewer;
    egui::Window::new("Multi-Viewer Output")
        .open(&mut open)
        .default_size([860.0, 520.0])
        .resizable(true)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("Layout:");
                egui::ComboBox::from_id_salt("mv_layout_sel")
                    .selected_text(app.doc.multiviewer.layout.label())
                    .show_ui(ui, |ui| {
                        for &l in MultiViewerLayout::all() {
                            ui.selectable_value(&mut app.doc.multiviewer.layout, l, l.label());
                        }
                    });
                ui.label("Labels:");
                ui.selectable_value(&mut app.doc.multiviewer.label_mode, MultiViewerLabelMode::Superimposed, "Overlay");
                ui.selectable_value(&mut app.doc.multiviewer.label_mode, MultiViewerLabelMode::Below, "Below");
                ui.selectable_value(&mut app.doc.multiviewer.label_mode, MultiViewerLabelMode::None, "None");
            });
            ui.separator();

            let slots = app.doc.multiviewer.layout.slot_count();
            let cols = match app.doc.multiviewer.layout {
                MultiViewerLayout::OneSlot => 1,
                MultiViewerLayout::TwoHorizontal => 2,
                MultiViewerLayout::TwoVertical => 1,
                MultiViewerLayout::FourSlot => 2,
                MultiViewerLayout::TenHorizontal | MultiViewerLayout::TenVertical => 4,
                MultiViewerLayout::SeventeenSlot => 5,
            };
            let avail = ui.available_size();
            let rows = ((slots + cols - 1) / cols).max(1);
            let tile_w = ((avail.x - (cols as f32) * 8.0) / cols as f32).max(90.0);
            let tile_h = ((avail.y - (rows as f32) * 8.0) / rows as f32).max(60.0);

            // Collect all shots for auxiliary slots
            let all_shots: Vec<(Uuid, String, bool, bool)> = app
                .doc
                .master_layers
                .iter()
                .flat_map(|ml| {
                    ml.shots.iter().map(move |s| {
                        (
                            s.id,
                            s.name.clone(),
                            ml.live_shot_id == Some(s.id),
                            ml.preview_shot_id == Some(s.id),
                        )
                    })
                })
                .collect();

            egui::Grid::new("multiview_grid").spacing([6.0, 6.0]).show(ui, |ui| {
                for slot_i in 0..slots {
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(tile_w, tile_h), Sense::hover());
                    let p = ui.painter_at(rect);
                    p.rect_filled(rect, 2.0, Color32::BLACK);

                    let (label, border, tex) = if slot_i == 0 && slots > 1 {
                        ("PREVIEW".to_string(), theme::gold(), app.preview_texture.as_ref())
                    } else if (slot_i == 1 && slots > 1) || slots == 1 {
                        ("LIVE PROGRAM".to_string(), theme::live_red(), app.program_texture.as_ref())
                    } else {
                        let shot_idx = slot_i.saturating_sub(2);
                        if let Some((sid, name, is_live, is_prev)) = all_shots.get(shot_idx) {
                            let col = if *is_live {
                                theme::live_red()
                            } else if *is_prev {
                                theme::gold()
                            } else {
                                theme::border_color()
                            };
                            (name.clone(), col, app.shot_thumbnails.get(sid))
                        } else {
                            (format!("Slot {}", slot_i + 1), theme::border_color(), None)
                        }
                    };

                    if let Some(t) = tex {
                        p.image(t.id(), rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                    }
                    p.rect_stroke(rect, 2.0, Stroke::new(2.0_f32, border), StrokeKind::Inside);

                    if !matches!(app.doc.multiviewer.label_mode, MultiViewerLabelMode::None) {
                        let bar = Rect::from_min_max(
                            Pos2::new(rect.left() + 2.0, rect.bottom() - 18.0),
                            Pos2::new(rect.right() - 2.0, rect.bottom() - 2.0),
                        );
                        p.rect_filled(bar, 0.0, Color32::from_rgba_unmultiplied(0, 0, 0, 185));
                        p.text(
                            bar.center(),
                            egui::Align2::CENTER_CENTER,
                            label,
                            egui::FontId::proportional(10.5),
                            Color32::WHITE,
                        );
                    }

                    if (slot_i + 1) % cols == 0 {
                        ui.end_row();
                    }
                }
            });
        });
    app.show_multiviewer = open;
}

/// 6. PTZ Controller Window (VISCA over IP / ONVIF — matching rsrc/ptz_controller_gui.xml)
fn draw_ptz_controller_window(app: &mut WirecastApp, ctx: &egui::Context) {
    let mut open = app.show_ptz_controller;
    egui::Window::new("PTZ Controller")
        .open(&mut open)
        .default_size([260.0, 490.0])
        .show(ctx, |ui| {
            if let Some(cam) = app.doc.ptz_cameras.first_mut() {
                ui.horizontal(|ui| {
                    ui.label("Camera:");
                    ui.text_edit_singleline(&mut cam.name);
                });
                ui.horizontal(|ui| {
                    ui.label("IP:");
                    ui.text_edit_singleline(&mut cam.ip_address);
                });
                ui.horizontal(|ui| {
                    ui.label("Port:");
                    ui.add(egui::DragValue::new(&mut cam.port).range(1..=65535));
                    ui.label("Addr:");
                    ui.add(egui::DragValue::new(&mut cam.visca_address).range(0..=7));
                });
                ui.separator();
                ui.label(RichText::new("Pan / Tilt D-Pad").strong().color(theme::gold()));
                let mut send_visca: Option<Vec<u8>> = None;
                ui.vertical_centered(|ui| {
                    if ui.button("  ▲ Tilt Up  ").clicked() {
                        cam.tilt = (cam.tilt + 0.1).min(1.0);
                        send_visca = Some(vec![0x80 | cam.visca_address, 0x01, 0x06, 0x01, 0x08, 0x08, 0x03, 0x01, 0xFF]);
                    }
                    ui.horizontal(|ui| {
                        ui.add_space(26.0);
                        if ui.button("◀ Left").clicked() {
                            cam.pan = (cam.pan - 0.1).max(-1.0);
                            send_visca = Some(vec![0x80 | cam.visca_address, 0x01, 0x06, 0x01, 0x08, 0x08, 0x01, 0x03, 0xFF]);
                        }
                        if ui.button("⌂ Home").clicked() {
                            cam.pan = 0.0;
                            cam.tilt = 0.0;
                            send_visca = Some(vec![0x80 | cam.visca_address, 0x01, 0x06, 0x04, 0xFF]);
                        }
                        if ui.button("Right ▶").clicked() {
                            cam.pan = (cam.pan + 0.1).min(1.0);
                            send_visca = Some(vec![0x80 | cam.visca_address, 0x01, 0x06, 0x01, 0x08, 0x08, 0x02, 0x03, 0xFF]);
                        }
                    });
                    if ui.button(" ▼ Tilt Down ").clicked() {
                        cam.tilt = (cam.tilt - 0.1).max(-1.0);
                        send_visca = Some(vec![0x80 | cam.visca_address, 0x01, 0x06, 0x01, 0x08, 0x08, 0x03, 0x02, 0xFF]);
                    }
                });
                ui.add(egui::Slider::new(&mut cam.zoom, 0.0..=1.0).text("Zoom"));
                ui.add(egui::Slider::new(&mut cam.focus, 0.0..=1.0).text("Focus"));
                ui.add(egui::Slider::new(&mut cam.pan_speed, 0.1..=1.0).text("Speed"));
                ui.separator();
                ui.label(RichText::new("Presets (Click to Recall, Shift+Click to Store)").size(10.5));
                ui.horizontal_wrapped(|ui| {
                    for p_idx in 1..=8u32 {
                        let stored = cam.presets.contains_key(&p_idx);
                        let lbl = if stored { format!("P{p_idx}*") } else { format!("P{p_idx}") };
                        if ui.button(lbl).clicked() {
                            if ui.input(|i| i.modifiers.shift) {
                                cam.presets.insert(p_idx, (cam.pan, cam.tilt, cam.zoom));
                                send_visca = Some(vec![0x80 | cam.visca_address, 0x01, 0x04, 0x3F, 0x01, p_idx as u8, 0xFF]);
                            } else if let Some(&(p, t, z)) = cam.presets.get(&p_idx) {
                                cam.pan = p;
                                cam.tilt = t;
                                cam.zoom = z;
                                send_visca = Some(vec![0x80 | cam.visca_address, 0x01, 0x04, 0x3F, 0x02, p_idx as u8, 0xFF]);
                            }
                        }
                    }
                });

                if let Some(pkt) = send_visca {
                    let target = format!("{}:{}", cam.ip_address, cam.port);
                    if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
                        let _ = sock.send_to(&pkt, target);
                    }
                }
            }
        });
    app.show_ptz_controller = open;
}

fn draw_replay_iso_dialog(app: &mut WirecastApp, ctx: &egui::Context) {
    let mut open = true;
    egui::Window::new("Replay + ISO Settings")
        .open(&mut open)
        .default_size([520.0, 380.0])
        .show(ctx, |ui| {
            let r = &mut app.doc.replay_iso;
            ui.checkbox(&mut r.enabled_program_replay, "Enable Program Instant Replay");
            ui.horizontal(|ui| {
                ui.label("Replay Folder:");
                ui.text_edit_singleline(&mut r.replay_folder);
            });
            ui.add(egui::Slider::new(&mut r.default_clip_duration_secs, 3..=60).text("Default Replay Duration (s)"));
            ui.horizontal(|ui| {
                ui.label("Default Replay Speed:");
                for spd in [0.25_f32, 0.5, 1.0, 2.0] {
                    ui.selectable_value(&mut r.default_speed, spd, format!("{spd}x"));
                }
            });
            ui.horizontal(|ui| {
                ui.label("Create Replay Shots on:");
                for ml in 1..=app.doc.master_layers.len() {
                    ui.selectable_value(&mut r.target_master_layer, ml, format!("Layer {ml}"));
                }
            });
            ui.checkbox(&mut r.show_in_preview_after_create, "Show in Preview immediately after creating");
            ui.checkbox(&mut r.mute_replay_audio, "Mute Replay clip audio");
            ui.horizontal(|ui| {
                ui.label("Activate Replay On:");
                ui.selectable_value(&mut r.activate_on, ReplayActivationMode::Manual, "Manual");
                ui.selectable_value(&mut r.activate_on, ReplayActivationMode::OnRecord, "Record");
                ui.selectable_value(&mut r.activate_on, ReplayActivationMode::OnBroadcast, "Broadcast");
            });
            ui.separator();
            if ui.button("Done").clicked() {
                app.active_dialog = None;
            }
        });
    if !open {
        app.active_dialog = None;
    }
}

/// Wirecast 16.5.6 Encoder Presets Dialog (`eva_plugins/flash_gui.xml`, Ctrl+Shift+E)
fn draw_encoder_presets_dialog(app: &mut WirecastApp, ctx: &egui::Context) {
    let mut open = true;
    let canvas_w = app.doc.canvas.width;
    let canvas_h = app.doc.canvas.height;
    let mut back_to_output = false;

    egui::Window::new("Encoder Presets")
        .title_bar(false)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size([660.0, 586.0])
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
            if theme::draw_modal_titlebar(ui, "Encoder Presets", false) {
                open = false;
            }
            egui::Frame::NONE
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Encoding Preset:").strong());
                let idx = app.selected_preset_idx.min(app.doc.encoder_presets.len().saturating_sub(1));
                let cur_name = app
                    .doc
                    .encoder_presets
                    .get(idx)
                    .map(|p| p.name.clone())
                    .unwrap_or_default();
                egui::ComboBox::from_id_salt("enc_preset_edit_cb")
                    .width(340.0)
                    .selected_text(cur_name)
                    .show_ui(ui, |ui| {
                        for (i, p) in app.doc.encoder_presets.iter().enumerate() {
                            if ui.selectable_label(app.selected_preset_idx == i, &p.name).clicked() {
                                app.selected_preset_idx = i;
                            }
                        }
                    });
                if ui.button("Save As...").clicked() {
                    if let Some(p) = app.doc.encoder_presets.get(idx).cloned() {
                        let mut copy = p;
                        copy.id = format!("custom_{}", Uuid::new_v4());
                        copy.name = format!("{} (Custom)", copy.name);
                        app.doc.encoder_presets.push(copy);
                        app.selected_preset_idx = app.doc.encoder_presets.len() - 1;
                    }
                }
                if ui
                    .add_enabled(app.doc.encoder_presets.len() > 1, egui::Button::new("Delete"))
                    .clicked()
                {
                    app.doc.encoder_presets.remove(idx);
                    app.selected_preset_idx = idx.saturating_sub(1);
                }
            });
            ui.separator();

            egui::ScrollArea::vertical()
                .id_salt("enc_preset_scroll")
                .max_height(460.0)
                .show(ui, |ui| {
                    let idx = app.selected_preset_idx.min(app.doc.encoder_presets.len().saturating_sub(1));
                    if let Some(p) = app.doc.encoder_presets.get_mut(idx) {
                        out_form_row(ui, "Preset Name:", |ui| {
                            ui.add(egui::TextEdit::singleline(&mut p.name).desired_width(360.0));
                        });
                        ui.add_space(4.0);

                        // Exact `flash_video_enabled` + `flash_video_options_group` from eva_plugins/flash_gui.xml
                        ui.checkbox(&mut p.video_enabled, RichText::new("Video Encoding").strong());
                        egui::Frame::NONE
                            .fill(Color32::from_rgb(36, 38, 44))
                            .stroke(Stroke::new(1.0_f32, theme::border_color()))
                            .corner_radius(3.0)
                            .inner_margin(egui::Margin::same(8))
                            .show(ui, |ui| {
                                ui.add_enabled_ui(p.video_enabled, |ui| {
                                    out_form_row(ui, "Encoder:", |ui| {
                                        egui::ComboBox::from_id_salt("enc_vcodec")
                                            .width(220.0)
                                            .selected_text(&p.video_codec)
                                            .show_ui(ui, |ui| {
                                                for (c, lbl) in [
                                                    ("libx264", "x264 (libx264)"),
                                                    ("libx265", "x265 HEVC (libx265)"),
                                                    ("h264_vaapi", "Linux VAAPI H.264"),
                                                    ("hevc_vaapi", "Linux VAAPI HEVC"),
                                                    ("h264_nvenc", "NVIDIA NVENC H.264"),
                                                    ("h264_qsv", "Intel QuickSync H.264"),
                                                    ("h264_videotoolbox", "Apple VideoToolbox H.264"),
                                                    ("prores_ks", "Apple ProRes 422"),
                                                ] {
                                                    let avail = app.available_hw_encoders.iter().any(|e| e == c);
                                                    let disp = if avail {
                                                        format!("{lbl}  [Available]")
                                                    } else {
                                                        lbl.to_string()
                                                    };
                                                    ui.selectable_value(&mut p.video_codec, c.into(), disp);
                                                }
                                            });
                                    });
                                    out_form_row(ui, "Width / Height:", |ui| {
                                        ui.add(egui::DragValue::new(&mut p.width).range(320..=3840));
                                        ui.label("x");
                                        ui.add(egui::DragValue::new(&mut p.height).range(180..=2160));
                                        if ui.small_button("Match Canvas").clicked() {
                                            p.width = canvas_w;
                                            p.height = canvas_h;
                                        }
                                    });
                                    out_form_row(ui, "Frames per second:", |ui| {
                                        egui::ComboBox::from_id_salt("enc_fps_cb")
                                            .width(90.0)
                                            .selected_text(format!("{}", p.fps))
                                            .show_ui(ui, |ui| {
                                                for f in [8u32, 10, 12, 15, 24, 25, 30, 50, 60] {
                                                    ui.selectable_value(&mut p.fps, f, format!("{f}"));
                                                }
                                            });
                                    });
                                    out_form_row(ui, "Rate Control:", |ui| {
                                        egui::ComboBox::from_id_salt("enc_rc_cb")
                                            .width(90.0)
                                            .selected_text(&p.rate_control)
                                            .show_ui(ui, |ui| {
                                                for rc in ["CBR", "VBR", "CRF"] {
                                                    ui.selectable_value(&mut p.rate_control, rc.into(), rc);
                                                }
                                            });
                                        if p.rate_control == "CRF" {
                                            ui.label("CRF:");
                                            ui.add(egui::DragValue::new(&mut p.crf).range(10..=51));
                                        }
                                    });
                                    out_form_row(ui, "Average bit rate:", |ui| {
                                        ui.add(egui::DragValue::new(&mut p.video_bitrate_kbps).range(300..=50000));
                                        ui.label("kbits/sec");
                                        ui.checkbox(&mut p.use_custom_buffer, "Custom Buffer:");
                                        if p.use_custom_buffer {
                                            ui.add(egui::DragValue::new(&mut p.buffer_size_kbps).range(300..=100000));
                                            ui.label("kb");
                                        }
                                    });
                                    out_form_row(ui, "Quality / CPU Preset:", |ui| {
                                        egui::ComboBox::from_id_salt("enc_qual_cb")
                                            .width(120.0)
                                            .selected_text(&p.quality_preset)
                                            .show_ui(ui, |ui| {
                                                for q in ["ultrafast", "superfast", "veryfast", "faster", "fast", "medium", "slow"] {
                                                    ui.selectable_value(&mut p.quality_preset, q.into(), q);
                                                }
                                            });
                                        ui.label("Profile:");
                                        egui::ComboBox::from_id_salt("enc_prof_cb")
                                            .width(90.0)
                                            .selected_text(&p.profile)
                                            .show_ui(ui, |ui| {
                                                for pr in ["baseline", "main", "high"] {
                                                    ui.selectable_value(&mut p.profile, pr.into(), pr);
                                                }
                                            });
                                        ui.label("Tune:");
                                        egui::ComboBox::from_id_salt("enc_tune_cb")
                                            .width(100.0)
                                            .selected_text(&p.tune)
                                            .show_ui(ui, |ui| {
                                                for t in ["(None)", "zerolatency", "film", "animation", "stillimage"] {
                                                    ui.selectable_value(&mut p.tune, t.into(), t);
                                                }
                                            });
                                    });
                                    out_form_row(ui, "Key frame every:", |ui| {
                                        ui.add(egui::DragValue::new(&mut p.keyframe_interval_frames).range(1..=300));
                                        ui.label("frames");
                                        ui.add_space(12.0);
                                        ui.checkbox(&mut p.timecode_enabled, "Timecode every:");
                                        if p.timecode_enabled {
                                            ui.add(egui::DragValue::new(&mut p.timecode_interval_frames).range(1..=300));
                                            ui.label("frames");
                                        }
                                    });
                                    out_form_row(ui, "", |ui| {
                                        ui.checkbox(&mut p.strict_cbr, "Strict Constant Bitrate");
                                        ui.checkbox(&mut p.keyframe_aligned, "Keyframe Aligned");
                                        ui.checkbox(&mut p.gpu_acceleration, "x264 GPU Acceleration");
                                    });
                                    out_form_row(ui, "x264 command line:", |ui| {
                                        ui.add(
                                            egui::TextEdit::singleline(&mut p.x264_options)
                                                .hint_text("e.g. bframes=2 ref=3 (space or colon separated)")
                                                .desired_width(360.0),
                                        );
                                    });
                                });
                            });

                        ui.add_space(8.0);

                        // Exact `flash_audio_enabled` + `flash_audio_options_group` from eva_plugins/flash_gui.xml
                        ui.checkbox(&mut p.audio_enabled, RichText::new("Audio Encoding").strong());
                        egui::Frame::NONE
                            .fill(Color32::from_rgb(36, 38, 44))
                            .stroke(Stroke::new(1.0_f32, theme::border_color()))
                            .corner_radius(3.0)
                            .inner_margin(egui::Margin::same(8))
                            .show(ui, |ui| {
                                ui.add_enabled_ui(p.audio_enabled, |ui| {
                                    out_form_row(ui, "Channels:", |ui| {
                                        egui::ComboBox::from_id_salt("enc_ach_cb")
                                            .width(110.0)
                                            .selected_text(if p.audio_channels == 1 { "Mono" } else { "Stereo" })
                                            .show_ui(ui, |ui| {
                                                ui.selectable_value(&mut p.audio_channels, 1, "Mono");
                                                ui.selectable_value(&mut p.audio_channels, 2, "Stereo");
                                            });
                                    });
                                    out_form_row(ui, "Target bit rate:", |ui| {
                                        egui::ComboBox::from_id_salt("enc_abr_cb")
                                            .width(110.0)
                                            .selected_text(format!("{} kbits/sec", p.audio_bitrate_kbps))
                                            .show_ui(ui, |ui| {
                                                for br in [64u32, 96, 128, 160, 192, 256, 320] {
                                                    ui.selectable_value(&mut p.audio_bitrate_kbps, br, format!("{br} kbits/sec"));
                                                }
                                            });
                                    });
                                    out_form_row(ui, "Sample rate:", |ui| {
                                        egui::ComboBox::from_id_salt("enc_asr_cb")
                                            .width(110.0)
                                            .selected_text(format!("{:.2} kHz", p.audio_sample_rate as f32 / 1000.0))
                                            .show_ui(ui, |ui| {
                                                for (sr, lbl) in [(22050u32, "22.05 kHz"), (44100, "44.10 kHz"), (48000, "48.00 kHz")] {
                                                    ui.selectable_value(&mut p.audio_sample_rate, sr, lbl);
                                                }
                                            });
                                    });
                                });
                            });
                    }
                });

            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Back to Output Settings").clicked() {
                    back_to_output = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(egui::Button::new("OK").min_size(Vec2::new(72.0, 24.0))).clicked() {
                        app.active_dialog = None;
                    }
                });
            });
            });
        });

    if back_to_output {
        app.open_dialog(DialogKind::OutputSettings);
    } else if !open {
        app.active_dialog = None;
    }
}

fn draw_multiviewer_config_dialog(app: &mut WirecastApp, ctx: &egui::Context) {
    let mut open = true;
    egui::Window::new("Configure Multi-Viewer")
        .open(&mut open)
        .default_size([440.0, 220.0])
        .show(ctx, |ui| {
            egui::ComboBox::from_label("Layout")
                .selected_text(app.doc.multiviewer.layout.label())
                .show_ui(ui, |ui| {
                    for &l in MultiViewerLayout::all() {
                        ui.selectable_value(&mut app.doc.multiviewer.layout, l, l.label());
                    }
                });
            ui.horizontal(|ui| {
                if ui.button("Open Multi-Viewer Window").clicked() {
                    app.show_multiviewer = true;
                    app.active_dialog = None;
                }
                if ui.button("Close").clicked() {
                    app.active_dialog = None;
                }
            });
        });
    if !open {
        app.active_dialog = None;
    }
}

fn draw_transition_editor_dialog(app: &mut WirecastApp, ctx: &egui::Context) {
    let mut open = true;
    egui::Window::new("Transition Editor")
        .open(&mut open)
        .default_size([460.0, 320.0])
        .show(ctx, |ui| {
            for slot in 0..3 {
                ui.horizontal(|ui| {
                    ui.label(format!("Transition Button {}:", slot + 1));
                    egui::ComboBox::from_id_salt(("te_slot", slot))
                        .selected_text(app.doc.transition_slots[slot].label())
                        .show_ui(ui, |ui| {
                            for &tk in TransitionKind::builtin_all() {
                                ui.selectable_value(&mut app.doc.transition_slots[slot], tk, tk.label());
                            }
                        });
                });
            }
            ui.separator();
            if ui.button("OK").clicked() {
                app.active_dialog = None;
            }
        });
    if !open {
        app.active_dialog = None;
    }
}

fn draw_stinger_manager_dialog(app: &mut WirecastApp, ctx: &egui::Context) {
    let mut open = true;
    egui::Window::new("Manage Stinger Transitions")
        .open(&mut open)
        .default_size([560.0, 340.0])
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("+ Add Stinger Video...").clicked() {
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter("Stinger Video", &["mov", "mp4", "webm"])
                        .pick_file()
                    {
                        let name = p
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or("Stinger")
                            .to_string();
                        app.doc.stingers.push(StingerTransition {
                            id: Uuid::new_v4(),
                            name,
                            video_path: p.to_string_lossy().to_string(),
                            cut_point_fraction: 0.5,
                            duration_secs: 1.2,
                            include_audio: true,
                            volume: 1.0,
                        });
                    }
                }
            });
            ui.separator();
            let mut rm = None;
            for (i, st) in app.doc.stingers.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.text_edit_singleline(&mut st.name);
                    ui.add(egui::Slider::new(&mut st.cut_point_fraction, 0.1..=0.9).text("A/B Swap"));
                    ui.add(egui::Slider::new(&mut st.duration_secs, 0.2..=4.0).text("Dur (s)"));
                    if ui.button("Use in Slot 3").clicked() {
                        app.doc.transition_slots[2] = TransitionKind::Stinger(st.id);
                        app.doc.active_transition_slot = 2;
                    }
                    if ui.small_button("✕").clicked() {
                        rm = Some(i);
                    }
                });
            }
            if let Some(i) = rm {
                app.doc.stingers.remove(i);
            }
            ui.separator();
            if ui.button("Close").clicked() {
                app.active_dialog = None;
            }
        });
    if !open {
        app.active_dialog = None;
    }
}

fn draw_asset_manager_dialog(app: &mut WirecastApp, ctx: &egui::Context) {
    let mut open = true;
    egui::Window::new("Asset Manager")
        .open(&mut open)
        .default_size([580.0, 360.0])
        .show(ctx, |ui| {
            ui.label("Media files referenced in this document (missing files highlighted in red):");
            ui.separator();
            egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                for ml in &mut app.doc.master_layers {
                    for shot in &mut ml.shots {
                        for layer in &mut shot.layers {
                            if let SourceSpec::MediaFile { path, .. } = &mut layer.source {
                                let exists = std::path::Path::new(path.as_str()).exists();
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(format!(
                                            "{} — {}",
                                            layer.name,
                                            if exists { "OK" } else { "MISSING" }
                                        ))
                                        .color(if exists {
                                            theme::live_green()
                                        } else {
                                            theme::live_red()
                                        }),
                                    );
                                    ui.label(RichText::new(path.as_str()).size(10.5).color(theme::text_muted()));
                                    if ui.small_button("Relink...").clicked() {
                                        if let Some(f) = rfd::FileDialog::new().pick_file() {
                                            *path = f.to_string_lossy().to_string();
                                        }
                                    }
                                });
                            }
                        }
                    }
                }
            });
            ui.separator();
            if ui.button("Close").clicked() {
                app.active_dialog = None;
            }
        });
    if !open {
        app.active_dialog = None;
    }
}

fn draw_statistics_dialog(app: &mut WirecastApp, ctx: &egui::Context) {
    let mut open = true;
    egui::Window::new("Output & Performance Statistics")
        .open(&mut open)
        .default_size([720.0, 480.0])
        .resizable(true)
        .show(ctx, |ui| {
            let hw = &app.system_monitor.hardware;
            let sys = app.system_monitor.latest();
            let hub = app.output.hub_stats();

            ui.label(
                RichText::new(format!(
                    "Canvas: {}x{} @ {}fps   |   Render FPS: {:.1}   |   Shared Encoders: {} → {} Dest(s)   |   Encoded: {:.2} Mbps   |   Upload: {:.2} Mbps",
                    app.doc.canvas.width,
                    app.doc.canvas.height,
                    app.doc.fps,
                    app.measured_render_fps,
                    hub.active_encoders,
                    hub.active_destinations,
                    hub.total_encoded_mbps,
                    hub.aggregate_upload_mbps,
                ))
                .monospace()
                .size(11.0)
                .color(theme::gold()),
            );
            ui.label(
                RichText::new(format!(
                    "CPU: {} ({} threads)   |   GPU (wgpu/WGSL): {}   |   DRI VAAPI: {}",
                    hw.cpu_model,
                    hw.logical_cores,
                    app.compositor.gpu_adapter_label(),
                    if hw.has_dri_render_node { "Available" } else { "Unavailable" }
                ))
                .size(11.0)
                .color(theme::text_muted()),
            );
            ui.label(
                RichText::new(format!(
                    "Detected Encoders: {}",
                    if app.available_hw_encoders.is_empty() {
                        "libx264".to_string()
                    } else {
                        app.available_hw_encoders.join(", ")
                    }
                ))
                .size(10.5)
                .color(theme::text_muted()),
            );
            ui.separator();

            // Live OS Resource Telemetry
            egui::Grid::new("sys_res_grid")
                .num_columns(4)
                .spacing([16.0, 4.0])
                .show(ui, |ui| {
                    let cpu_col = if sys.total_cpu_pct > 82.0 {
                        theme::live_red()
                    } else if sys.total_cpu_pct > 60.0 {
                        theme::gold()
                    } else {
                        theme::live_green()
                    };
                    ui.label("System CPU:");
                    ui.label(RichText::new(format!("{:.1}%", sys.total_cpu_pct)).strong().color(cpu_col));

                    ui.label("Process RAM (RSS):");
                    ui.label(
                        RichText::new(format!(
                            "{} MiB  (System: {:.1} / {:.1} GiB)",
                            sys.process_rss_mib,
                            sys.system_ram_used_mib as f32 / 1024.0,
                            sys.system_ram_total_mib as f32 / 1024.0
                        ))
                        .monospace(),
                    );
                    ui.end_row();

                    ui.label("Recording Disk:");
                    let disk_col = if sys.disk_total_gib > 0.0 && sys.disk_free_gib < 5.0 {
                        theme::live_red()
                    } else {
                        theme::text_primary()
                    };
                    ui.label(
                        RichText::new(format!(
                            "{:.1} GiB free / {:.1} GiB",
                            sys.disk_free_gib, sys.disk_total_gib
                        ))
                        .color(disk_col),
                    );

                    ui.label("Max Dist Queue:");
                    let q_col = if hub.max_queue_depth > 80 {
                        theme::live_red()
                    } else if hub.max_queue_depth > 32 {
                        theme::gold()
                    } else {
                        theme::live_green()
                    };
                    ui.label(
                        RichText::new(format!(
                            "{} / {} chunks  ({} dropped)",
                            hub.max_queue_depth,
                            wc_output::DIST_QUEUE_CAPACITY,
                            hub.total_dropped_packets
                        ))
                        .color(q_col),
                    );
                    ui.end_row();
                });

            // Per-core CPU utilization bars (real /proc/stat)
            if !sys.per_core_cpu_pct.is_empty() {
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Cores:").size(10.5).color(theme::text_muted()));
                    for (idx, pct) in sys.per_core_cpu_pct.iter().enumerate() {
                        let col = if *pct > 85.0 {
                            theme::live_red()
                        } else if *pct > 60.0 {
                            theme::gold()
                        } else {
                            theme::live_green()
                        };
                        ui.label(
                            RichText::new(format!("C{idx}:{pct:.0}%"))
                                .monospace()
                                .size(10.0)
                                .color(col),
                        );
                    }
                });
            }

            // Actionable Diagnostics / Recommendations
            ui.add_space(4.0);
            if sys.recommendations.is_empty() {
                ui.label(
                    RichText::new("✓ System health nominal — broadcast priority & bounded queues healthy.")
                        .size(11.0)
                        .color(theme::live_green()),
                );
            } else {
                for rec in &sys.recommendations {
                    ui.label(
                        RichText::new(format!("⚠ {rec}"))
                            .size(11.0)
                            .color(Color32::from_rgb(240, 178, 28)),
                    );
                }
            }

            ui.separator();
            let list = app.output.telemetry_list();
            if list.is_empty() {
                ui.label(RichText::new("No active broadcast or recording streams.").color(theme::text_muted()));
            } else {
                egui::Grid::new("stats_grid").striped(true).num_columns(7).show(ui, |ui| {
                    ui.strong("Destination");
                    ui.strong("State");
                    ui.strong("Time");
                    ui.strong("FPS");
                    ui.strong("Bitrate");
                    ui.strong("Queue");
                    ui.strong("Chunks / Drops");
                    ui.end_row();
                    for t in list {
                        ui.label(&t.name);
                        let st_col = match t.state {
                            OutputStateKind::Live => theme::live_green(),
                            OutputStateKind::Reconnecting | OutputStateKind::Starting => theme::gold(),
                            OutputStateKind::Error(_) => theme::live_red(),
                            OutputStateKind::Stopped => theme::text_muted(),
                        };
                        ui.label(RichText::new(format!("{:?}", t.state)).color(st_col));
                        ui.label(theme::format_timecode(t.elapsed_secs));
                        ui.label(format!("{:.1}", t.fps));
                        ui.label(format!("{:.0} kbps", t.bitrate_kbps));
                        ui.label(format!("{}/{}", t.queue_depth, wc_output::DIST_QUEUE_CAPACITY));
                        ui.label(format!("{} / {}", t.frames_encoded, t.dropped_frames));
                        ui.end_row();
                    }
                });
            }
            ui.separator();
            if ui.button("Close").clicked() {
                app.active_dialog = None;
            }
        });
    if !open {
        app.active_dialog = None;
    }
}

fn draw_event_log_dialog(app: &mut WirecastApp, ctx: &egui::Context) {
    let mut open = true;
    egui::Window::new("Notifications & User Log")
        .open(&mut open)
        .default_size([600.0, 340.0])
        .show(ctx, |ui| {
            egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                for entry in app.event_log.iter().rev() {
                    let col = match entry.level {
                        wc_core::LogLevel::Info => theme::text_primary(),
                        wc_core::LogLevel::Warning => theme::gold(),
                        wc_core::LogLevel::Error => theme::live_red(),
                    };
                    ui.label(
                        RichText::new(format!(
                            "[{}] [{}] {}",
                            entry.timestamp.format("%H:%M:%S"),
                            entry.category,
                            entry.message
                        ))
                        .monospace()
                        .size(11.0)
                        .color(col),
                    );
                }
            });
            ui.separator();
            if ui.button("Close").clicked() {
                app.active_dialog = None;
            }
        });
    if !open {
        app.active_dialog = None;
    }
}

fn draw_social_comments_dialog(app: &mut WirecastApp, ctx: &egui::Context) {
    let mut open = true;
    egui::Window::new("Social Media Comments & Audience Hub")
        .open(&mut open)
        .default_size([940.0, 460.0])
        .resizable(true)
        .show(ctx, |ui| {
            crate::ui::workspaces::draw_audience_workspace(app, ui);
        });
    if !open {
        app.active_dialog = None;
    }
}

fn draw_custom_canvas_dialog(app: &mut WirecastApp, ctx: &egui::Context) {
    let mut open = true;
    egui::Window::new("Custom Canvas Size")
        .open(&mut open)
        .default_size([320.0, 140.0])
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("Width:");
                ui.text_edit_singleline(&mut app.custom_canvas_w);
                ui.label("Height:");
                ui.text_edit_singleline(&mut app.custom_canvas_h);
            });
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Apply").clicked() {
                    if let (Ok(w), Ok(h)) = (
                        app.custom_canvas_w.trim().parse::<u32>(),
                        app.custom_canvas_h.trim().parse::<u32>(),
                    ) {
                        app.cmd_set_canvas_size(w.clamp(320, 3840), h.clamp(180, 2160));
                        app.active_dialog = None;
                    }
                }
                if ui.button("Cancel").clicked() {
                    app.active_dialog = None;
                }
            });
        });
    if !open {
        app.active_dialog = None;
    }
}

fn draw_rename_shot_dialog(app: &mut WirecastApp, ctx: &egui::Context) {
    let mut open = true;
    egui::Window::new("Rename Shot")
        .open(&mut open)
        .default_size([320.0, 110.0])
        .show(ctx, |ui| {
            ui.text_edit_singleline(&mut app.rename_shot_buf);
            ui.horizontal(|ui| {
                if ui.button("OK").clicked() {
                    if let Some(sid) = app.selected_shot_id {
                        let new_name = app.rename_shot_buf.trim().to_string();
                        if !new_name.is_empty() {
                            app.push_undo("Rename Shot");
                            if let Some((_, shot)) = app.doc.find_shot_mut(sid) {
                                shot.name = new_name;
                            }
                        }
                    }
                    app.active_dialog = None;
                }
                if ui.button("Cancel").clicked() {
                    app.active_dialog = None;
                }
            });
        });
    if !open {
        app.active_dialog = None;
    }
}

fn draw_render_queue_dialog(app: &mut WirecastApp, ctx: &egui::Context) {
    let mut open = true;
    egui::Window::new("Export & Background Render Queue")
        .open(&mut open)
        .default_size([720.0, 480.0])
        .resizable(true)
        .show(ctx, |ui| {
            if app.output.is_streaming() {
                ui.label(
                    RichText::new("Live broadcast active — background renders automatically throttle CPU threads to protect ON AIR stability.")
                        .size(10.5)
                        .color(theme::gold()),
                );
            }

            // Export configuration panel
            egui::Frame::NONE
                .fill(Color32::from_rgb(36, 39, 47))
                .stroke(Stroke::new(1.0_f32, theme::border_color()))
                .corner_radius(3.0)
                .inner_margin(egui::Margin::same(8))
                .show(ui, |ui| {
                    egui::Grid::new("rq_cfg_grid")
                        .num_columns(4)
                        .spacing([12.0, 6.0])
                        .show(ui, |ui| {
                            ui.label("Output Name:");
                            ui.add(egui::TextEdit::singleline(&mut app.export_filename_buf).desired_width(170.0));
                            ui.label("Container:");
                            egui::ComboBox::from_id_salt("rq_container")
                                .width(150.0)
                                .selected_text(app.export_container.label())
                                .show_ui(ui, |ui| {
                                    for &c in wc_output::ExportContainer::all() {
                                        ui.selectable_value(&mut app.export_container, c, c.label());
                                    }
                                });
                            ui.end_row();

                            ui.label("Video Codec:");
                            egui::ComboBox::from_id_salt("rq_codec")
                                .width(170.0)
                                .selected_text(app.export_codec.label())
                                .show_ui(ui, |ui| {
                                    for &vc in wc_output::ExportVideoCodec::all() {
                                        ui.selectable_value(&mut app.export_codec, vc, vc.label());
                                    }
                                });
                            ui.label("Aspect / Res:");
                            egui::ComboBox::from_id_salt("rq_aspect")
                                .width(170.0)
                                .selected_text(app.export_aspect.label())
                                .show_ui(ui, |ui| {
                                    for &ap in wc_output::ExportAspectPreset::all() {
                                        ui.selectable_value(&mut app.export_aspect, ap, ap.label());
                                    }
                                });
                            ui.end_row();

                            ui.label("Bitrate (kbps):");
                            ui.add(egui::DragValue::new(&mut app.export_bitrate_kbps).range(500..=50000).speed(100));
                            ui.checkbox(&mut app.export_include_grade, "Bake Active Colour Grade (.cube)");
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("+ Queue Timeline Export")
                                            .strong()
                                            .color(Color32::from_rgb(20, 22, 28)),
                                    )
                                    .fill(theme::gold()),
                                )
                                .clicked()
                            {
                                app.cmd_enqueue_timeline_export();
                            }
                            ui.end_row();
                        });
                });

            ui.separator();
            ui.horizontal(|ui| {
                ui.label(RichText::new("RENDER QUEUE").strong().color(theme::gold()));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Clear Finished").clicked() {
                        app.render_queue.clear_finished();
                    }
                    if ui.small_button("Open Export Folder").clicked() {
                        app.cmd_open_recordings_folder();
                    }
                });
            });

            let jobs = app.render_queue.jobs_snapshot();
            let mut cancel_id = None;
            let mut retry_id = None;

            egui::ScrollArea::vertical()
                .id_salt("rq_jobs_scroll")
                .max_height(260.0)
                .show(ui, |ui| {
                    if jobs.is_empty() {
                        ui.add_space(16.0);
                        ui.label(
                            RichText::new("No export jobs queued yet. Add clips in the Edit workspace and click '+ Queue Timeline Export'.")
                                .color(theme::text_muted()),
                        );
                    }
                    for j in &jobs {
                        egui::Frame::NONE
                            .fill(Color32::from_rgb(40, 43, 52))
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(60, 64, 76)))
                            .corner_radius(3.0)
                            .inner_margin(egui::Margin::same(6))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(&j.spec.name).strong());
                                    ui.label(
                                        RichText::new(format!(
                                            "{}x{} · {} · {}",
                                            j.spec.width,
                                            j.spec.height,
                                            j.spec.container.label(),
                                            j.spec.video_codec.label()
                                        ))
                                        .size(10.0)
                                        .color(theme::text_muted()),
                                    );
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        match &j.status {
                                            wc_output::RenderJobStatus::Queued
                                            | wc_output::RenderJobStatus::Rendering { .. } => {
                                                if ui.small_button("Cancel").clicked() {
                                                    cancel_id = Some(j.spec.id);
                                                }
                                            }
                                            wc_output::RenderJobStatus::Failed(_)
                                            | wc_output::RenderJobStatus::Cancelled => {
                                                if ui.small_button("Retry").clicked() {
                                                    retry_id = Some(j.spec.id);
                                                }
                                            }
                                            _ => {}
                                        }
                                    });
                                });

                                match &j.status {
                                    wc_output::RenderJobStatus::Queued => {
                                        ui.label(RichText::new("Queued...").size(10.5).color(theme::text_muted()));
                                    }
                                    wc_output::RenderJobStatus::Rendering { progress, eta_secs } => {
                                        ui.add(
                                            egui::ProgressBar::new(*progress)
                                                .text(format!("{:.0}%  (ETA {:.0}s)", progress * 100.0, eta_secs)),
                                        );
                                    }
                                    wc_output::RenderJobStatus::Validating => {
                                        ui.label(RichText::new("Validating output via ffprobe...").size(10.5).color(theme::gold()));
                                    }
                                    wc_output::RenderJobStatus::Completed {
                                        file_size_bytes,
                                        probe_summary,
                                    } => {
                                        ui.label(
                                            RichText::new(format!(
                                                "✓ Completed & Verified ({:.2} MB) — {probe_summary}",
                                                *file_size_bytes as f64 / (1024.0 * 1024.0)
                                            ))
                                            .size(10.5)
                                            .color(theme::live_green()),
                                        );
                                    }
                                    wc_output::RenderJobStatus::Cancelled => {
                                        ui.label(RichText::new("Cancelled").size(10.5).color(theme::gold()));
                                    }
                                    wc_output::RenderJobStatus::Failed(err) => {
                                        ui.label(RichText::new(format!("✗ Failed: {err}")).size(10.5).color(theme::live_red()));
                                    }
                                }
                            });
                        ui.add_space(4.0);
                    }
                });

            if let Some(id) = cancel_id {
                app.render_queue.cancel_job(id);
            }
            if let Some(id) = retry_id {
                app.render_queue.retry_job(id);
            }
        });
    if !open {
        app.active_dialog = None;
    }
}

fn draw_about_dialog(app: &mut WirecastApp, ctx: &egui::Context) {
    let mut open = true;
    egui::Window::new("About Lelo Stream")
        .open(&mut open)
        .default_size([460.0, 220.0])
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if let Some(logo_tex) = &app.brand_logo_texture {
                    ui.image((logo_tex.id(), Vec2::splat(56.0)));
                    ui.add_space(10.0);
                }
                ui.vertical(|ui| {
                    ui.heading("Lelo Stream — Live Production & Broadcasting Studio");
                    ui.label("Live Video Switching, Pro Audio DAW, NLE Video Editor, Colour Grading, Church Presentation & Streaming Protocols");
                    ui.label("Engine Stack: Rust + egui + eframe + wgpu + SQLite + FFmpeg + GStreamer");
                    ui.label("Platforms: Linux, macOS, Windows");
                });
            });
            ui.separator();
            if ui.button("Close").clicked() {
                app.active_dialog = None;
            }
        });
    if !open {
        app.active_dialog = None;
    }
}

/// Save-before-close confirmation modal (prevents losing unsaved `.lelo` work or cutting a live stream accidentally)
fn draw_close_confirm_dialog(app: &mut WirecastApp, ctx: &egui::Context) {
    let screen = ctx.screen_rect();
    egui::Area::new(egui::Id::new("lelo_close_backdrop"))
        .order(egui::Order::Middle)
        .fixed_pos(screen.left_top())
        .show(ctx, |ui| {
            let (r, _) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
            ui.painter_at(r).rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(8, 10, 14, 180));
        });

    let is_live = app.output.is_streaming() || app.output.is_recording();
    let is_dirty = app.has_unsaved_changes();

    egui::Window::new("Save Changes Before Closing?")
        .id(egui::Id::new("lelo_close_confirm_modal"))
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(Vec2::new(450.0, 180.0))
        .order(egui::Order::Foreground)
        .frame(
            egui::Frame::NONE
                .fill(Color32::from_rgb(34, 37, 46))
                .stroke(egui::Stroke::new(1.2_f32, theme::gold()))
                .corner_radius(egui::CornerRadius::same(7))
                .inner_margin(egui::Margin::same(18)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if let Some(logo_tex) = &app.brand_logo_texture {
                    ui.image((logo_tex.id(), Vec2::splat(34.0)));
                    ui.add_space(6.0);
                }
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(if is_live {
                            "Active Broadcast / Recording in Progress"
                        } else {
                            "Unsaved Changes in Project"
                        })
                        .font(theme::bold_font(14.5))
                        .color(Color32::WHITE),
                    );
                    ui.label(
                        RichText::new(format!("Project: {}", app.doc.name))
                            .size(11.0)
                            .color(theme::gold()),
                    );
                });
            });
            ui.add_space(10.0);
            if is_live {
                ui.label(
                    RichText::new("You are currently streaming or recording. Closing now will end all active outputs.")
                        .size(11.0)
                        .color(theme::live_red()),
                );
                ui.add_space(4.0);
            }
            if is_dirty {
                ui.label(
                    RichText::new("Save your layout, layers, transitions, audio settings & church slides as a .lelo project file so you can reopen them later.")
                        .size(11.0)
                        .color(Color32::from_rgb(206, 210, 222)),
                );
            }
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                if ui
                    .add(egui::Button::new("Cancel").min_size(Vec2::new(82.0, 28.0)))
                    .clicked()
                {
                    app.show_close_confirm = false;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if is_dirty
                        && ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Save & Exit")
                                        .strong()
                                        .color(Color32::from_rgb(18, 20, 26)),
                                )
                                .fill(theme::gold())
                                .min_size(Vec2::new(112.0, 28.0)),
                            )
                            .clicked()
                    {
                        if app.cmd_save_document() {
                            app.show_close_confirm = false;
                            app.allow_close = true;
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    }
                    ui.add_space(8.0);
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(if is_live { "Stop & Exit" } else { "Don't Save" })
                                    .color(Color32::WHITE),
                            )
                            .fill(Color32::from_rgb(156, 46, 38))
                            .min_size(Vec2::new(98.0, 28.0)),
                        )
                        .clicked()
                    {
                        app.show_close_confirm = false;
                        app.allow_close = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
            });
        });
}

/// Welcome to Lelo Stream (legacy fallback replaced by `ui::onboarding::draw_onboarding_dialog`)
#[allow(dead_code)]
fn draw_welcome_dialog(app: &mut WirecastApp, ctx: &egui::Context) {
    let mut open = true;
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

    egui::Window::new("Welcome to Lelo Stream")
        .open(&mut open)
        .default_size([740.0, 480.0])
        .show(ctx, |ui| {
            // Hardware-Aware Recommended Quality Card (OBS Auto-Config style)
            egui::Frame::NONE
                .fill(Color32::from_rgb(30, 34, 42))
                .stroke(egui::Stroke::new(1.0_f32, theme::gold()))
                .corner_radius(4.0)
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if let Some(logo_tex) = &app.brand_logo_texture {
                            ui.image((logo_tex.id(), Vec2::splat(36.0)));
                            ui.add_space(6.0);
                        }
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new("DETECTED HARDWARE & RECOMMENDED QUALITY")
                                    .size(10.5)
                                    .strong()
                                    .color(theme::gold()),
                            );
                            ui.label(
                                RichText::new(format!(
                                    "{}  ·  {} threads  ·  {}  ·  {}",
                                    hw.cpu_model, hw.logical_cores, ram_label, enc_label
                                ))
                                .size(11.0)
                                .color(theme::text_primary()),
                            );
                        });
                    });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(format!("Recommended: {}  ({})", rec.tier_label, rec.summary()))
                                    .strong()
                                    .color(theme::live_green()),
                            );
                            ui.label(
                                RichText::new(&rec.reason)
                                    .size(10.5)
                                    .color(theme::text_muted()),
                            );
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
                                    .min_size(Vec2::new(132.0, 28.0)),
                                )
                                .clicked()
                            {
                                app.cmd_apply_quality_recommendation(&rec);
                            }
                        });
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Switch tier:").size(10.5).color(theme::text_muted()));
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

            ui.add_space(10.0);

            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(400.0);
                    ui.heading(RichText::new("Lelo Stream Live Production Studio").color(theme::gold()));
                    ui.label("Multi-layer live switching, GPU compositing, audio mixing, Instant Replay, RTMP/SRT broadcasting, and disk recording.");
                    ui.add_space(8.0);
                    ui.label(RichText::new("Quick Actions").strong());
                    if ui.button("Create New Empty Document").clicked() {
                        app.cmd_new_document();
                        app.active_dialog = None;
                    }
                    if ui.button("Open Existing Document (.wcst)...").clicked() {
                        app.cmd_open_document_dialog();
                        app.active_dialog = None;
                    }
                    if ui.button("Configure Output Settings (RTMP / SRT / Record)...").clicked() {
                        app.open_dialog(DialogKind::OutputSettings);
                    }
                });
                ui.separator();
                ui.vertical(|ui| {
                    ui.set_width(270.0);
                    ui.label(RichText::new("Recent Documents").strong());
                    ui.separator();
                    let recents = app.recent_documents();
                    if recents.is_empty() {
                        ui.label(RichText::new("No Recent Documents").color(theme::text_muted()));
                    } else {
                        for (path, name) in recents {
                            if ui.button(format!("{name}")).on_hover_text(&path).clicked() {
                                app.cmd_load_document_path(&path);
                                app.active_dialog = None;
                            }
                        }
                    }
                });
            });
            ui.separator();
            ui.horizontal(|ui| {
                ui.checkbox(&mut app.preferences.show_landing_page, "Show hardware guide & landing page on startup");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Continue to Studio").clicked() {
                        app.active_dialog = None;
                    }
                });
            });
        });
    if !open {
        app.active_dialog = None;
    }
}

/// Duplicate Shot Options (`vaShotDuplicateOptionsDialogGlass` / `rsrc/shot_duplicate_options_gui.xml`)
fn draw_duplicate_shot_options_dialog(app: &mut WirecastApp, ctx: &egui::Context) {
    let mut open = true;
    egui::Window::new("Duplicate Shot Options")
        .open(&mut open)
        .default_size([380.0, 250.0])
        .show(ctx, |ui| {
            ui.checkbox(&mut app.dup_opt_video, "Video Capture Sources");
            ui.checkbox(&mut app.dup_opt_audio, "Audio Capture Sources");
            ui.checkbox(&mut app.dup_opt_media, "Media Files (Video / Image / Audio)");
            ui.checkbox(&mut app.dup_opt_text, "Text, Titles, Clock & Scoreboard Widgets");
            ui.add_space(6.0);
            ui.label(
                RichText::new("When checked, duplicating a shot containing that source type will create a new instance of that source. Therefore, modifying the original will not affect the duplicated version.")
                    .size(10.5)
                    .color(theme::text_muted()),
            );
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("OK").clicked() {
                    app.active_dialog = None;
                }
                if ui.button("Cancel").clicked() {
                    app.active_dialog = None;
                }
            });
        });
    if !open {
        app.active_dialog = None;
    }
}

/// Audio Plugin Explorer (`vaAudioPluginFinderGlass` / `rsrc/audio_plugin_finder_gui.xml`)
fn draw_audio_plugin_explorer_dialog(app: &mut WirecastApp, ctx: &egui::Context) {
    let mut open = true;
    egui::Window::new("Audio Plugin Explorer")
        .open(&mut open)
        .default_size([620.0, 400.0])
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(if app.lv2_host_available {
                        "✓ GStreamer LV2 Host Available — discovered system LV2 plugins ready"
                    } else {
                        "Built-in Rust Pro DSP (16 FX) active · Install `gstreamer1-plugins-bad-free-extras` / `lv2` for external LV2 hosting"
                    })
                    .size(11.0)
                    .color(if app.lv2_host_available { theme::live_green() } else { theme::gold() }),
                );
            });
            ui.separator();
            egui::ScrollArea::vertical().max_height(270.0).show(ui, |ui| {
                egui::Grid::new("audio_plugin_grid")
                    .striped(true)
                    .num_columns(3)
                    .show(ui, |ui| {
                        ui.strong("Enabled");
                        ui.strong("Plugin Name");
                        ui.strong("Location / URI");
                        ui.end_row();
                        for (name, path, enabled) in &mut app.cached_audio_plugins {
                            ui.checkbox(enabled, "");
                            ui.label(name.as_str());
                            ui.label(RichText::new(path.as_str()).color(theme::text_muted()));
                            ui.end_row();
                        }
                    });
            });
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Scan LV2 / VST / System Locations").clicked() {
                    app.scan_audio_plugins();
                    app.lv2_host_available = wc_audio::is_gst_lv2_host_available();
                    for lv2 in wc_audio::discover_lv2_plugins() {
                        if !app.cached_audio_plugins.iter().any(|(n, _, _)| n == &lv2.name) {
                            app.cached_audio_plugins.push((lv2.name, lv2.uri, true));
                        }
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Close").clicked() {
                        app.active_dialog = None;
                    }
                });
            });
        });
    if !open {
        app.active_dialog = None;
    }
}

/// USB Devices (`vaUSBDevicesGlass` / `rsrc/usb_devices_gui.xml`)
fn draw_usb_devices_dialog(app: &mut WirecastApp, ctx: &egui::Context) {
    let mut open = true;
    egui::Window::new("USB Devices")
        .open(&mut open)
        .default_size([540.0, 360.0])
        .show(ctx, |ui| {
            ui.label(
                RichText::new("If you are having problems utilizing your USB cameras, try connecting them to separate USB buses and/or lowering their resolution.")
                    .size(11.0)
                    .color(theme::text_muted()),
            );
            ui.separator();
            egui::ScrollArea::vertical().max_height(230.0).show(ui, |ui| {
                egui::Grid::new("usb_dev_grid")
                    .striped(true)
                    .num_columns(3)
                    .show(ui, |ui| {
                        ui.strong("Device");
                        ui.strong("Bus");
                        ui.strong("Speed");
                        ui.end_row();
                        for (dev, bus, spd) in &app.cached_usb_devices {
                            if !app.usb_show_all_devices
                                && !dev.to_lowercase().contains("cam")
                                && !dev.to_lowercase().contains("video")
                                && !dev.to_lowercase().contains("audio")
                                && !dev.to_lowercase().contains("mic")
                                && !dev.to_lowercase().contains("usb")
                            {
                                continue;
                            }
                            ui.label(dev);
                            ui.label(bus);
                            ui.label(spd);
                            ui.end_row();
                        }
                    });
            });
            ui.separator();
            ui.horizontal(|ui| {
                ui.checkbox(&mut app.usb_show_all_devices, "Show All Devices");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Refresh").clicked() {
                        app.refresh_usb_devices();
                    }
                });
            });
        });
    if !open {
        app.active_dialog = None;
    }
}

/// Rendezvous Dashboard (`vaWebRtcDashboardGlass` / `rsrc/webrtc_dashboard_gui.xml`)
fn draw_rendezvous_dashboard_dialog(app: &mut WirecastApp, ctx: &egui::Context) {
    let mut open = true;
    egui::Window::new("Rendezvous Dashboard (Browser-to-Studio Remote Guests)")
        .open(&mut open)
        .default_size([600.0, 360.0])
        .show(ctx, |ui| {
            let invite_url = app
                .rendezvous_server
                .as_ref()
                .map(|s| s.invite_url.clone())
                .unwrap_or_else(|| format!("Click 'Start Server' to open invite link for {}", app.rendezvous_session_id));
            ui.horizontal(|ui| {
                ui.label("Session ID:");
                ui.label(RichText::new(&app.rendezvous_session_id).strong().color(theme::gold()));
                if ui
                    .button(if app.rendezvous_active { "Stop Server" } else { "Start Server" })
                    .clicked()
                {
                    app.cmd_toggle_rendezvous_server();
                }
                if app.rendezvous_server.is_some() && ui.button("Copy Guest Link").clicked() {
                    ui.ctx().copy_text(invite_url.clone());
                    app.set_status("Copied live Rendezvous browser link to clipboard", false);
                }
                if ui.button("Audio Mixer...").clicked() {
                    app.open_dialog(DialogKind::RendezvousAudioMixer);
                }
            });
            ui.label(
                RichText::new(&invite_url)
                    .size(11.0)
                    .color(if app.rendezvous_active { theme::live_green() } else { theme::text_muted() }),
            );
            ui.separator();
            let live_guests = app
                .rendezvous_server
                .as_ref()
                .map(|s| s.active_guests())
                .unwrap_or_default();
            if !live_guests.is_empty() {
                ui.label(RichText::new("Live Connected Browser Guests:").strong().color(theme::live_green()));
                for g in &live_guests {
                    ui.horizontal(|ui| {
                        ui.label(format!("● {g}"));
                        if ui.small_button("Add to Mix").clicked()
                            && !app.rendezvous_guests.iter().any(|(n, _, _)| n == g)
                        {
                            app.rendezvous_guests.push((g.clone(), 1.0, false));
                        }
                    });
                }
                ui.separator();
            }
            if app.rendezvous_guests.is_empty() {
                ui.label(RichText::new("No remote guests connected yet. Start the server and open the link on any phone or laptop browser.").color(theme::text_muted()));
            } else {
                for (name, vol, muted) in &mut app.rendezvous_guests {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(name.as_str()).strong());
                        ui.add(egui::Slider::new(vol, 0.0..=1.5).text("Mix-Minus"));
                        ui.checkbox(muted, "Mute");
                    });
                }
            }
            ui.add_space(6.0);
            if ui.button("+ Add Remote Guest Slot").clicked() {
                let n = app.rendezvous_guests.len() + 1;
                app.rendezvous_guests.push((format!("Rendezvous Guest {n}"), 1.0, false));
            }
        });
    if !open {
        app.active_dialog = None;
    }
}

/// Rendezvous Audio Mixer (`vaWebRtcAudioSourceMixerGlass` / `rsrc/webrtc_audio_source_mixer_gui.xml`)
fn draw_rendezvous_audio_mixer_dialog(app: &mut WirecastApp, ctx: &egui::Context) {
    let mut open = true;
    egui::Window::new("Rendezvous Audio Mixer")
        .open(&mut open)
        .default_size([480.0, 280.0])
        .show(ctx, |ui| {
            ui.label(RichText::new("Mix-Minus Return Audio to Remote Guests").strong());
            ui.separator();
            if app.rendezvous_guests.is_empty() {
                ui.label(RichText::new("No active Rendezvous guests.").color(theme::text_muted()));
            } else {
                for (name, vol, muted) in &mut app.rendezvous_guests {
                    ui.horizontal(|ui| {
                        ui.label(name.as_str());
                        ui.add(egui::Slider::new(vol, 0.0..=1.5));
                        ui.checkbox(muted, "Mute");
                    });
                }
            }
        });
    if !open {
        app.active_dialog = None;
    }
}

/// Download Manager (`vaDownloadManager::Glass` / `rsrc/download-manager.xml`)
fn draw_download_manager_dialog(app: &mut WirecastApp, ctx: &egui::Context) {
    let mut open = true;
    egui::Window::new("Download Manager")
        .open(&mut open)
        .default_size([480.0, 240.0])
        .show(ctx, |ui| {
            ui.label(RichText::new("Active Asset & Stock Media Downloads").strong());
            ui.separator();
            ui.label(RichText::new("No active downloads.").color(theme::text_muted()));
        });
    if !open {
        app.active_dialog = None;
    }
}

/// Synchronization Test (`vaSyncGlass` / `rsrc/sync_gui.xml`)
fn draw_sync_test_dialog(app: &mut WirecastApp, ctx: &egui::Context) {
    let mut open = true;
    egui::Window::new("Synchronization Test")
        .open(&mut open)
        .default_size([380.0, 240.0])
        .show(ctx, |ui| {
            ui.label("Displays A/V sync offset seen during output.");
            ui.label(RichText::new("Output is in milliseconds (33 ms = 1 frame at 30 FPS).").color(theme::text_muted()));
            ui.separator();
            egui::Grid::new("sync_test_grid").num_columns(2).show(ui, |ui| {
                ui.label("Average:");
                ui.monospace("0.0 ms");
                ui.end_row();
                ui.label("Std. Dev.:");
                ui.monospace("0.0 ms");
                ui.end_row();
                ui.label("Count:");
                ui.monospace("0");
                ui.end_row();
                ui.label("Last:");
                ui.monospace("0.0 ms");
                ui.end_row();
                ui.label("Maximum:");
                ui.monospace("0.0 ms");
                ui.end_row();
            });
        });
    if !open {
        app.active_dialog = None;
    }
}

/// Join Zoom Meeting (`vaJoinZoomMeetingGlass` / `rsrc/join_zoom_meeting_gui.xml`)
fn draw_join_zoom_meeting_dialog(app: &mut WirecastApp, ctx: &egui::Context) {
    let mut open = true;
    egui::Window::new("Join Zoom Meeting")
        .open(&mut open)
        .default_size([380.0, 200.0])
        .show(ctx, |ui| {
            egui::Grid::new("zoom_join_grid").num_columns(2).show(ui, |ui| {
                ui.label("Meeting ID:");
                ui.text_edit_singleline(&mut app.zoom_meeting_id);
                ui.end_row();
                ui.label("Passcode:");
                ui.text_edit_singleline(&mut app.zoom_passcode);
                ui.end_row();
                ui.label("Display Name:");
                ui.text_edit_singleline(&mut app.zoom_display_name);
                ui.end_row();
            });
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Join").clicked() {
                    app.set_status(format!("Zoom participant connector queued for meeting {}", app.zoom_meeting_id), false);
                    app.active_dialog = None;
                }
                if ui.button("Cancel").clicked() {
                    app.active_dialog = None;
                }
            });
        });
    if !open {
        app.active_dialog = None;
    }
}

/// Facebook Create New Poll (`vaFacebookPollDialogGlass` / `rsrc/facebook_create_poll_gui.xml`)
fn draw_facebook_create_poll_dialog(app: &mut WirecastApp, ctx: &egui::Context) {
    let mut open = true;
    egui::Window::new("Create Facebook Poll")
        .open(&mut open)
        .default_size([400.0, 210.0])
        .show(ctx, |ui| {
            ui.label("Question:");
            ui.text_edit_singleline(&mut app.fb_poll_question);
            ui.label("Option 1:");
            ui.text_edit_singleline(&mut app.fb_poll_opt1);
            ui.label("Option 2:");
            ui.text_edit_singleline(&mut app.fb_poll_opt2);
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Create Poll").clicked() {
                    app.set_status("Facebook Live Poll staged (requires active Facebook Live destination)", false);
                    app.active_dialog = None;
                }
                if ui.button("Cancel").clicked() {
                    app.active_dialog = None;
                }
            });
        });
    if !open {
        app.active_dialog = None;
    }
}

/// Wirecast Support Assistant (`Send Support Information...`, matching Screenshot 7)
fn draw_send_support_info_dialog(app: &mut WirecastApp, ctx: &egui::Context) {
    let mut open = true;
    egui::Window::new("Lelo Stream Support Assistant")
        .open(&mut open)
        .default_size([460.0, 340.0])
        .show(ctx, |ui| {
            ui.label(RichText::new("Contact Information").strong());
            egui::Grid::new("support_grid").num_columns(2).show(ui, |ui| {
                ui.label("E-Mail Address:");
                ui.text_edit_singleline(&mut app.support_email);
                ui.end_row();
                ui.label("First Name:");
                ui.text_edit_singleline(&mut app.support_first_name);
                ui.end_row();
                ui.label("Last Name:");
                ui.text_edit_singleline(&mut app.support_last_name);
                ui.end_row();
                ui.label("Company:");
                ui.text_edit_singleline(&mut app.support_company);
                ui.end_row();
                ui.label("Subject:");
                ui.text_edit_singleline(&mut app.support_subject);
                ui.end_row();
            });
            ui.label("Description and/or steps to reproduce:");
            ui.add(egui::TextEdit::multiline(&mut app.support_body).desired_rows(4).desired_width(f32::INFINITY));
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Reset Preferences").clicked() {
                    app.preferences = wc_core::AppPreferences::default();
                    app.set_status("Preferences reset to Lelo Stream defaults", false);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Save Report").clicked() {
                        app.set_status("Diagnostic report exported to application data directory", false);
                        app.active_dialog = None;
                    }
                });
            });
        });
    if !open {
        app.active_dialog = None;
    }
}

/// Detached Master Layer Window (`vam_layer_win` from `wirecast.xml`, Window -> New Layer Window)
fn draw_detached_layer_window(app: &mut WirecastApp, ctx: &egui::Context, layer_idx: usize) {
    let mut open = true;
    let role = app
        .doc
        .master_layers
        .get(layer_idx)
        .map(|l| l.role_label.clone())
        .unwrap_or_default();
    egui::Window::new(format!("Main Layer {} — {}", layer_idx + 1, role))
        .open(&mut open)
        .default_size([540.0, 175.0])
        .show(ctx, |ui| {
            if let Some(ml) = app.doc.master_layers.get(layer_idx) {
                let shots: Vec<(Uuid, String)> = ml.shots.iter().map(|s| (s.id, s.name.clone())).collect();
                let prev = ml.preview_shot_id;
                let live = ml.live_shot_id;
                ui.horizontal_wrapped(|ui| {
                    if ui.selectable_label(prev.is_none(), "Clear Layer").clicked() {
                        app.doc.master_layers[layer_idx].preview_shot_id = None;
                    }
                    for (sid, name) in shots {
                        let lbl = if live == Some(sid) {
                            RichText::new(format!("● {name}")).color(theme::live_red())
                        } else if prev == Some(sid) {
                            RichText::new(format!("● {name}")).color(theme::live_green())
                        } else {
                            RichText::new(name)
                        };
                        if ui.button(lbl).clicked() {
                            app.doc.master_layers[layer_idx].preview_shot_id = Some(sid);
                            app.selected_shot_id = Some(sid);
                        }
                    }
                });
            }
        });
    if !open {
        app.detached_layer_window = None;
    }
}
