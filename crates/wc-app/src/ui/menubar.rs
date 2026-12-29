use crate::app::{DialogKind, WirecastApp};
use crate::theme;
use egui::{Color32, RichText, Ui};
use wc_core::{CanvasSize, DisplayMode, ShotBinZoom, TransitionSpeed};

/// Complete 10-Menu Wirecast 16.5.6 Menubar (matching rsrc/wirecast.xml & patois_common_en.xml)
pub fn draw_menubar(app: &mut WirecastApp, ctx: &egui::Context) {
    egui::TopBottomPanel::top("wirecast_menubar")
        .exact_height(26.0)
        .frame(
            egui::Frame::NONE
                .fill(theme::menu_bg())
                .inner_margin(egui::Margin { left: 6, right: 0, top: 0, bottom: 0 }),
        )
        .show(ctx, |ui| {
            // Subtle outer resize handles when using custom borderless frame on Linux / Windows
            #[cfg(not(target_os = "macos"))]
            draw_window_resize_handles(ctx);

            egui::menu::bar(ui, |ui| {
                // 1. File
                ui.menu_button("File", |ui| {
                    if ui.button("New...                          Ctrl+N").clicked() {
                        app.cmd_new_document();
                        ui.close_menu();
                    }
                    if ui.button("Load Demo Production...").clicked() {
                        app.cmd_load_tutorial_document();
                        ui.close_menu();
                    }
                    if ui.button("Production Templates (19)...").clicked() {
                        app.show_design_studio = true;
                        ui.close_menu();
                    }
                    if ui.button("Open...                         Ctrl+O").clicked() {
                        app.cmd_open_document_dialog();
                        ui.close_menu();
                    }
                    ui.menu_button("Open Recent", |ui| {
                        let recents = app.recent_documents();
                        if recents.is_empty() {
                            ui.label(RichText::new("No recent documents").color(theme::text_muted()));
                        } else {
                            for (path, name) in recents {
                                if ui.button(format!("{name}  ({path})")).clicked() {
                                    app.cmd_load_document_path(&path);
                                    ui.close_menu();
                                }
                            }
                        }
                    });
                    ui.separator();
                    if ui.button("Import Media...         Ctrl+Shift+I").clicked() {
                        app.cmd_import_media_dialog(2);
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Save                            Ctrl+S").clicked() {
                        app.cmd_save_document();
                        ui.close_menu();
                    }
                    if ui.button("Save As...              Ctrl+Shift+S").clicked() {
                        app.cmd_save_document_as();
                        ui.close_menu();
                    }
                    if ui
                        .add_enabled(
                            app.has_crash_recovery,
                            egui::Button::new("Recover Last Autosave..."),
                        )
                        .clicked()
                    {
                        app.cmd_recover_autosave();
                        ui.close_menu();
                    }
                    if ui.button("Export / Render Queue...").clicked() {
                        app.open_dialog(DialogKind::RenderQueue);
                        ui.close_menu();
                    }
                    ui.separator();
                    if let Some(pid) = app.active_playlist_tab {
                        if ui.button("Close Playlist Tab").clicked() {
                            app.open_playlist_tabs.retain(|&x| x != pid);
                            app.active_playlist_tab = None;
                            ui.close_menu();
                        }
                    }
                    if ui.button("Close Window                    Ctrl+W").clicked() {
                        app.request_close_app(ctx);
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Preferences...                  Ctrl+,").clicked() {
                        app.open_dialog(DialogKind::Preferences);
                        ui.close_menu();
                    }
                    if ui.checkbox(&mut app.always_on_top, "Always On Top").changed() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
                            if app.always_on_top {
                                egui::WindowLevel::AlwaysOnTop
                            } else {
                                egui::WindowLevel::Normal
                            },
                        ));
                    }
                    ui.separator();
                    if ui.button("Exit                            Ctrl+Q").clicked() {
                        app.request_close_app(ctx);
                    }
                });

                // 2. Edit
                ui.menu_button("Edit", |ui| {
                    let undo_txt = app
                        .undo_stack
                        .undo_label()
                        .map(|l| format!("Undo {l}   Ctrl+Z"))
                        .unwrap_or_else(|| "Undo   Ctrl+Z".into());
                    if ui
                        .add_enabled(app.undo_stack.can_undo(), egui::Button::new(undo_txt))
                        .clicked()
                    {
                        app.cmd_undo();
                        ui.close_menu();
                    }
                    let redo_txt = app
                        .undo_stack
                        .redo_label()
                        .map(|l| format!("Redo {l}   Ctrl+Shift+Z"))
                        .unwrap_or_else(|| "Redo   Ctrl+Shift+Z".into());
                    if ui
                        .add_enabled(app.undo_stack.can_redo(), egui::Button::new(redo_txt))
                        .clicked()
                    {
                        app.cmd_redo();
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Cut Shot                        Ctrl+X").clicked() {
                        app.cmd_cut_selected_shot();
                        ui.close_menu();
                    }
                    if ui.button("Copy Shot                       Ctrl+C").clicked() {
                        app.cmd_copy_selected_shot();
                        ui.close_menu();
                    }
                    if ui.button("Paste Shot                      Ctrl+V").clicked() {
                        app.cmd_paste_shot();
                        ui.close_menu();
                    }
                    if ui
                        .add_enabled(
                            app.clipboard_shot.is_some() && app.selected_shot_id.is_some(),
                            egui::Button::new("Special Paste (Attributes)  Ctrl+Alt+V"),
                        )
                        .clicked()
                    {
                        app.cmd_special_paste_shot();
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Edit Shot                       Ctrl+E").clicked() {
                        app.inspector_open = true;
                        ui.close_menu();
                    }
                    if ui.button("Open Video Editor (NLE Timeline)...").clicked() {
                        app.show_nle_editor = true;
                        ui.close_menu();
                    }
                    if ui.button("Open Colour Grading & Live Scopes").clicked() {
                        app.inspector_open = true;
                        app.inspector_tab = wc_core::InspectorTab::VideoFilters;
                        ui.close_menu();
                    }
                    if ui.button("Rename Shot...                  Ctrl+R").clicked() {
                        app.open_rename_selected_shot();
                        ui.close_menu();
                    }
                    if ui.button("Duplicate Shot                  Ctrl+D").clicked() {
                        app.cmd_duplicate_selected_shot();
                        ui.close_menu();
                    }
                    if ui.button("Duplicate Shot Options...").clicked() {
                        app.open_dialog(DialogKind::DuplicateShotOptions);
                        ui.close_menu();
                    }
                    if ui.button("Delete Shot             Ctrl+Backspace").clicked() {
                        app.cmd_delete_selected_shot();
                        ui.close_menu();
                    }
                    ui.separator();
                    ui.menu_button("Lock", |ui| {
                        if ui.button("Lock All                Ctrl+Alt+L").clicked() {
                            app.doc.lock_msd = true;
                            app.doc.lock_preview = true;
                            app.doc.lock_shot_edit = true;
                            ui.close_menu();
                        }
                        if ui.button("Unlock All              Ctrl+Alt+U").clicked() {
                            app.doc.lock_msd = false;
                            app.doc.lock_preview = false;
                            app.doc.lock_shot_edit = false;
                            ui.close_menu();
                        }
                        ui.separator();
                        ui.checkbox(&mut app.doc.lock_msd, "Lock Main Layers");
                        ui.checkbox(&mut app.doc.lock_preview, "Lock Preview");
                        ui.checkbox(&mut app.doc.lock_shot_edit, "Lock Shot Editing");
                    });
                    ui.menu_button("Move to Layer", |ui| {
                        for idx in 0..app.doc.master_layers.len() {
                            let label = format!(
                                "Main Layer {} ({})",
                                idx + 1,
                                app.doc.master_layers[idx].role_label
                            );
                            if ui.button(label).clicked() {
                                app.cmd_move_selected_shot_to_layer(idx);
                                ui.close_menu();
                            }
                        }
                    });
                });

                // 3. Switch
                ui.menu_button("Switch", |ui| {
                    if ui.button("Go                              Ctrl+G").clicked() {
                        app.cmd_go_live();
                        ui.close_menu();
                    }
                    ui.separator();
                    for slot in 0..3 {
                        let name = app.doc.transition_slots[slot].label();
                        let active = app.doc.active_transition_slot == slot;
                        if ui
                            .selectable_label(
                                active,
                                format!("Transition {}: {}    Ctrl+{}", slot + 1, name, slot + 1),
                            )
                            .clicked()
                        {
                            app.doc.active_transition_slot = slot;
                            ui.close_menu();
                        }
                    }
                    ui.menu_button("Transition Speed", |ui| {
                        for &spd in TransitionSpeed::all() {
                            if ui
                                .selectable_label(
                                    app.doc.transition_speed == spd,
                                    format!("{} ({:.2}s)", spd.label(), spd.duration_secs()),
                                )
                                .clicked()
                            {
                                app.doc.transition_speed = spd;
                                ui.close_menu();
                            }
                        }
                    });
                    if ui.button("Edit Transitions...").clicked() {
                        app.open_dialog(DialogKind::TransitionEditor);
                        ui.close_menu();
                    }
                    if ui.button("Manage Stinger Transitions...").clicked() {
                        app.open_dialog(DialogKind::StingerManager);
                        ui.close_menu();
                    }
                    ui.separator();
                    ui.checkbox(&mut app.doc.auto_live, "AutoLive   (Ctrl+L)");
                    ui.checkbox(&mut app.doc.flip_flop, "Live/Preview Swap   (Ctrl+Alt+W)");
                    ui.separator();
                    ui.menu_button("Layer Visibility", |ui| {
                        for idx in 0..app.doc.master_layers.len() {
                            let label = format!(
                                "Main Layer {} ({})   Alt+{}",
                                idx + 1,
                                app.doc.master_layers[idx].role_label,
                                idx + 1
                            );
                            ui.checkbox(&mut app.doc.master_layers[idx].visible, label);
                        }
                    });
                    ui.separator();
                    ui.checkbox(&mut app.disable_ptz_recall, "Disable PTZ Recall");
                });

                // 4. Media
                ui.menu_button("Media", |ui| {
                    if ui.button("Start Playing All Movies        Ctrl+P").clicked() {
                        app.media.set_all_media_playing(true);
                        ui.close_menu();
                    }
                    if ui.button("Pause All Movies          Ctrl+Shift+P").clicked() {
                        app.media.set_all_media_playing(false);
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Shuffle Active Playlist     Ctrl+Alt+S").clicked() {
                        app.cmd_shuffle_active_playlist();
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Import Media to NLE Bin...").clicked() {
                        app.show_nle_editor = true;
                        app.cmd_import_media_to_bin();
                        ui.close_menu();
                    }
                    if ui.button("Show Asset Manager...").clicked() {
                        app.open_dialog(DialogKind::AssetManager);
                        ui.close_menu();
                    }
                });

                // 4b. Source (Sports, News, Design, Video Editor & Production Sources)
                ui.menu_button("Source", |ui| {
                    if ui.button("Add Shot / Source...").clicked() {
                        app.add_source_target_layer = 2;
                        app.add_source_target_shot = None;
                        app.add_source_category = "All".into();
                        app.open_dialog(DialogKind::AddSource);
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Sports Production (Scoreboards & Clock)...").clicked() {
                        app.show_sports_studio = true;
                        ui.close_menu();
                    }
                    if ui.button("News Studio (Headlines, Ticker & Slate)...").clicked() {
                        app.show_news_studio = true;
                        ui.close_menu();
                    }
                    if ui.button("Podcasts & Talk Shows (Nameplates, Topics & Multi-Cam)...").clicked() {
                        app.show_podcast_studio = true;
                        ui.close_menu();
                    }
                    if ui.button("Design & Broadcast Templates (19)...").clicked() {
                        app.show_design_studio = true;
                        ui.close_menu();
                    }
                    if ui.button("Mini Lower Third & Scoreboard Designer...").clicked() {
                        app.mini_designer.show_window = true;
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Church Presentation & Worship Studio...").clicked() {
                        app.church.show_workspace_window = true;
                        ui.close_menu();
                    }
                    if ui.button("Church Projector Output (2nd Display)...").clicked() {
                        app.church.show_projector_window = true;
                        ui.close_menu();
                    }
                    if ui.button("Church Stage Display (Isolated)...").clicked() {
                        app.church.show_stage_window = true;
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Video Editor (Multi-Track NLE Timeline)...").clicked() {
                        app.show_nle_editor = true;
                        ui.close_menu();
                    }
                    ui.separator();
                    let slate_on = app.doc.emergency_slate.active;
                    if ui
                        .button(if slate_on {
                            "Clear Emergency Standby Slate"
                        } else {
                            "Take Emergency Standby Slate ON AIR"
                        })
                        .clicked()
                    {
                        app.doc.emergency_slate.active = !slate_on;
                        ui.close_menu();
                    }
                });

                // 5. Output
                ui.menu_button("Output", |ui| {
                    if ui.button("Output Settings...              Ctrl+Y").clicked() {
                        app.open_dialog(DialogKind::OutputSettings);
                        ui.close_menu();
                    }
                    if ui.button("Protocol & Connection Manager (SRT / RIST / WHIP / HLS / DASH)...").clicked() {
                        app.protocol_ui.show_window = true;
                        ui.close_menu();
                    }
                    if ui.button("Pre-Broadcast Checklist & Test...").clicked() {
                        app.cmd_run_pre_broadcast_check();
                        app.open_dialog(DialogKind::PreBroadcastChecklist);
                        ui.close_menu();
                    }
                    ui.separator();
                    let stream_label = if app.output.is_streaming() {
                        "Stop Network Broadcast          Ctrl+B"
                    } else {
                        "Start Network Broadcast         Ctrl+B"
                    };
                    if ui.button(stream_label).clicked() {
                        app.cmd_toggle_streaming();
                        ui.close_menu();
                    }
                    let rec_label = if app.output.is_recording() {
                        "Stop Record to Disk             Ctrl+K"
                    } else {
                        "Start Record to Disk            Ctrl+K"
                    };
                    if ui.button(rec_label).clicked() {
                        app.cmd_toggle_recording();
                        ui.close_menu();
                    }
                    let stem_label = if app.audio.is_stem_recording() {
                        "Stop Multitrack Audio Stems"
                    } else {
                        "Record Multitrack Audio Stems (WAV/FLAC)"
                    };
                    if ui.button(stem_label).clicked() {
                        app.cmd_toggle_stem_recording();
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Show Recordings Folder    Ctrl+Shift+R").clicked() {
                        app.cmd_open_recordings_folder();
                        ui.close_menu();
                    }
                    if ui.button("Export / Render Queue...").clicked() {
                        app.open_dialog(DialogKind::RenderQueue);
                        ui.close_menu();
                    }
                    if ui.button("Create Live Snapshot            Alt+C").clicked() {
                        app.cmd_take_live_snapshot();
                        ui.close_menu();
                    }
                    ui.separator();
                    ui.menu_button("Multi-Viewer Output", |ui| {
                        if ui.button("Toggle Multi-Viewer Window  Ctrl+Alt+M").clicked() {
                            app.show_multiviewer = !app.show_multiviewer;
                            ui.close_menu();
                        }
                        if ui.button("Configure Multi-Viewer...").clicked() {
                            app.open_dialog(DialogKind::MultiViewerConfig);
                            ui.close_menu();
                        }
                    });
                    ui.menu_button("Secondary Display Live Output", |ui| {
                        let sec_lbl = if app.secondary_live_out {
                            "Disable Secondary Live Output"
                        } else {
                            "Enable Secondary Live Output"
                        };
                        if ui.button(sec_lbl).clicked() {
                            app.cmd_toggle_secondary_live_output();
                            ui.close_menu();
                        }
                    });
                    ui.menu_button("Virtual Camera Out", |ui| {
                        let vc_label = if app.output.is_virtual_camera_running() {
                            "Stop Virtual Camera"
                        } else {
                            "Start Virtual Camera (v4l2loopback)"
                        };
                        if ui.button(vc_label).clicked() {
                            app.cmd_toggle_virtual_camera();
                            ui.close_menu();
                        }
                        ui.separator();
                        ui.checkbox(&mut app.vcam_flip_h, "Flip Video Horizontally");
                        ui.separator();
                        if ui
                            .selectable_label(app.vcam_resolution.is_none(), "Match Canvas")
                            .clicked()
                        {
                            app.vcam_resolution = None;
                        }
                        for &(lbl, w, h) in &[
                            ("QVGA 4:3 (320x240)", 320u32, 240u32),
                            ("360p 16:9 (640x360)", 640, 360),
                            ("VGA 4:3 (640x480)", 640, 480),
                            ("QHD 540p (960x540)", 960, 540),
                            ("HD 720p (1280x720)", 1280, 720),
                            ("HD 1080p (1920x1080)", 1920, 1080),
                        ] {
                            if ui
                                .selectable_label(app.vcam_resolution == Some((w, h)), lbl)
                                .clicked()
                            {
                                app.vcam_resolution = Some((w, h));
                            }
                        }
                        ui.separator();
                        if ui.checkbox(&mut app.vmic_active, "Virtual Microphone Out").changed() {
                            app.set_status(
                                if app.vmic_active {
                                    "Virtual Microphone Out enabled (PulseAudio/PipeWire monitor sink)"
                                } else {
                                    "Virtual Microphone Out disabled"
                                },
                                false,
                            );
                        }
                    });
                    ui.separator();
                    ui.menu_button("Canvas Size", |ui| {
                        for &(label, w, h) in CanvasSize::presets() {
                            let active = app.doc.canvas.width == w && app.doc.canvas.height == h;
                            if ui.selectable_label(active, label).clicked() {
                                app.cmd_set_canvas_size(w, h);
                                ui.close_menu();
                            }
                        }
                        ui.separator();
                        if ui.button("Custom...").clicked() {
                            app.custom_canvas_w = app.doc.canvas.width.to_string();
                            app.custom_canvas_h = app.doc.canvas.height.to_string();
                            app.open_dialog(DialogKind::CustomCanvasSize);
                            ui.close_menu();
                        }
                    });
                    if ui.button("Show Statistics...").clicked() {
                        app.open_dialog(DialogKind::Statistics);
                        ui.close_menu();
                    }
                });

                // 6. Layout
                ui.menu_button("Layout", |ui| {
                    ui.checkbox(&mut app.doc.show_master_audio, "Show Final Mix Meters");
                    ui.checkbox(&mut app.inspector_open, "Show Shot Editor Inspector");
                    ui.separator();
                    if ui
                        .selectable_label(
                            app.doc.display_mode == DisplayMode::PreviewAndLive,
                            "Show Live and Preview",
                        )
                        .clicked()
                    {
                        app.doc.display_mode = DisplayMode::PreviewAndLive;
                        ui.close_menu();
                    }
                    if ui
                        .selectable_label(
                            app.doc.display_mode == DisplayMode::PreviewOnly,
                            "Show Preview Only",
                        )
                        .clicked()
                    {
                        app.doc.display_mode = DisplayMode::PreviewOnly;
                        ui.close_menu();
                    }
                    if ui
                        .selectable_label(
                            app.doc.display_mode == DisplayMode::LiveOnly,
                            "Show Live Only",
                        )
                        .clicked()
                    {
                        app.doc.display_mode = DisplayMode::LiveOnly;
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Zoom Shot List In               Ctrl+=").clicked() {
                        app.cmd_zoom_shot_bin(true);
                        ui.close_menu();
                    }
                    if ui.button("Zoom Shot List Out              Ctrl+-").clicked() {
                        app.cmd_zoom_shot_bin(false);
                        ui.close_menu();
                    }
                    ui.menu_button("Zoom Layers To", |ui| {
                        if ui
                            .selectable_label(app.doc.shot_bin_zoom == ShotBinZoom::Small, "50%")
                            .clicked()
                        {
                            app.doc.shot_bin_zoom = ShotBinZoom::Small;
                            ui.close_menu();
                        }
                        if ui
                            .selectable_label(app.doc.shot_bin_zoom == ShotBinZoom::Medium, "100%")
                            .clicked()
                        {
                            app.doc.shot_bin_zoom = ShotBinZoom::Medium;
                            ui.close_menu();
                        }
                        if ui
                            .selectable_label(app.doc.shot_bin_zoom == ShotBinZoom::Large, "200%")
                            .clicked()
                        {
                            app.doc.shot_bin_zoom = ShotBinZoom::Large;
                            ui.close_menu();
                        }
                    });
                    ui.separator();
                    ui.menu_button("Go To Layer", |ui| {
                        let keys = ["Ctrl+Shift+T", "Ctrl+Shift+F", "Ctrl+Shift+N", "Ctrl+Shift+B", "Ctrl+Shift+A"];
                        for idx in 0..app.doc.master_layers.len() {
                            let label = format!(
                                "Main Layer {} ({})   {}",
                                idx + 1,
                                app.doc.master_layers[idx].role_label,
                                keys[idx]
                            );
                            if ui.button(label).clicked() {
                                app.cmd_go_to_layer(idx);
                                ui.close_menu();
                            }
                        }
                    });
                });

                // 7. Replay+ISO
                ui.menu_button("Replay+ISO", |ui| {
                    let iso_txt = if app.replay.is_active() {
                        "Stop Replay + ISO Buffer"
                    } else {
                        "Start Replay + ISO Buffer"
                    };
                    if ui.button(iso_txt).clicked() {
                        app.cmd_toggle_replay_iso();
                        ui.close_menu();
                    }
                    if ui.button("Replay Mark In").clicked() {
                        app.replay.mark_in();
                        ui.close_menu();
                    }
                    if ui.button("Create Replay Shot              R").clicked() {
                        app.cmd_create_replay_shot();
                        ui.close_menu();
                    }
                    if ui.button("Save All Replay Shots").clicked() {
                        app.cmd_save_all_replay_shots();
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Configure Replay+ISO...").clicked() {
                        app.open_dialog(DialogKind::ReplayIsoSettings);
                        ui.close_menu();
                    }
                });

                // 8. Social (Unified Social Media Comments & Audience Hub, Facebook Poll, Zoom)
                ui.menu_button("Social", |ui| {
                    if ui.button("Social Media Comments & Audience Hub...").clicked() {
                        app.open_dialog(DialogKind::SocialComments);
                        ui.close_menu();
                    }
                    ui.separator();
                    ui.menu_button("Facebook", |ui| {
                        if ui.button("Create New Poll...").clicked() {
                            app.open_dialog(DialogKind::FacebookCreatePoll);
                            ui.close_menu();
                        }
                    });
                    ui.menu_button("Zoom", |ui| {
                        if ui.button("Join Zoom Meeting...").clicked() {
                            app.open_dialog(DialogKind::JoinZoomMeeting);
                            ui.close_menu();
                        }
                    });
                });

                // 9. Window (exact 12 entries from wirecast.xml)
                ui.menu_button("Window", |ui| {
                    if ui.button("Welcome to Lelo Stream").clicked() {
                        app.open_dialog(DialogKind::Welcome);
                        ui.close_menu();
                    }
                    if ui.button("Encoder Presets...        Ctrl+Shift+E").clicked() {
                        app.open_dialog(DialogKind::EncoderPresets);
                        ui.close_menu();
                    }
                    if ui.button("Audio Mixer                     Ctrl+U").clicked() {
                        app.show_audio_mixer = !app.show_audio_mixer;
                        ui.close_menu();
                    }
                    if ui.button("Audio Plugin Explorer...").clicked() {
                        app.scan_audio_plugins();
                        app.open_dialog(DialogKind::AudioPluginExplorer);
                        ui.close_menu();
                    }
                    if ui.button("PTZ Controller...").clicked() {
                        app.show_ptz_controller = !app.show_ptz_controller;
                        ui.close_menu();
                    }
                    if ui.button("USB Devices...").clicked() {
                        app.refresh_usb_devices();
                        app.open_dialog(DialogKind::UsbDevices);
                        ui.close_menu();
                    }
                    if ui.button("Rendezvous Dashboard...").clicked() {
                        app.open_dialog(DialogKind::RendezvousDashboard);
                        ui.close_menu();
                    }
                    if ui.button("Rendezvous Audio Mixer...").clicked() {
                        app.open_dialog(DialogKind::RendezvousAudioMixer);
                        ui.close_menu();
                    }
                    if ui.button("Download Manager...").clicked() {
                        app.open_dialog(DialogKind::DownloadManager);
                        ui.close_menu();
                    }
                    if ui.button("Notifications...").clicked() {
                        app.open_dialog(DialogKind::EventLog);
                        ui.close_menu();
                    }
                    ui.separator();
                    ui.menu_button("New Layer Window", |ui| {
                        for idx in 0..app.doc.master_layers.len() {
                            let label = format!(
                                "Main Layer {} ({})",
                                idx + 1,
                                app.doc.master_layers[idx].role_label
                            );
                            if ui.button(label).clicked() {
                                app.detached_layer_window = Some(idx);
                                ui.close_menu();
                            }
                        }
                    });
                    if ui.button("Sync Test...").clicked() {
                        app.open_dialog(DialogKind::SyncTest);
                        ui.close_menu();
                    }
                });

                // 10. Help (exact items from wirecast.xml & Screenshot 7)
                ui.menu_button("Help", |ui| {
                    if ui.button("Onboarding Tour & Hardware Guide...").clicked() {
                        app.onboarding.step = 0;
                        app.open_dialog(DialogKind::Welcome);
                        ui.close_menu();
                    }
                    if ui.button("Create Document for Tutorial").clicked() {
                        app.cmd_load_tutorial_document();
                        ui.close_menu();
                    }
                    if ui.button("Keyboard Shortcuts Reference").clicked() {
                        app.prefs_tab = 5;
                        app.open_dialog(DialogKind::Preferences);
                        ui.close_menu();
                    }
                    if ui.button("Scripting / OSC Remote API...").clicked() {
                        app.prefs_tab = 6;
                        app.open_dialog(DialogKind::Preferences);
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Send Support Information...").clicked() {
                        app.open_dialog(DialogKind::SendSupportInfo);
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("About Lelo Stream").clicked() {
                        app.open_dialog(DialogKind::About);
                        ui.close_menu();
                    }
                });

                // Right-aligned crisp custom window controls (−, □, ×) + drag bar + ON AIR / REC badges
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    #[cfg(not(target_os = "macos"))]
                    {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        let btn_size = egui::Vec2::new(40.0, 26.0);
                        let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));

                        // Close button (×) — crisp anti-aliased diagonal cross with broadcast red hover
                        let (close_r, close_resp) =
                            ui.allocate_exact_size(btn_size, egui::Sense::click());
                        let close_p = ui.painter_at(close_r);
                        if close_resp.hovered() {
                            close_p.rect_filled(close_r, 0.0, theme::live_red());
                        }
                        let cc = close_r.center();
                        let arm = 4.6_f32;
                        let close_col = if close_resp.hovered() {
                            Color32::WHITE
                        } else {
                            Color32::from_rgb(218, 222, 232)
                        };
                        let close_st = egui::Stroke::new(1.55_f32, close_col);
                        close_p.line_segment(
                            [egui::Pos2::new(cc.x - arm, cc.y - arm), egui::Pos2::new(cc.x + arm, cc.y + arm)],
                            close_st,
                        );
                        close_p.line_segment(
                            [egui::Pos2::new(cc.x + arm, cc.y - arm), egui::Pos2::new(cc.x - arm, cc.y + arm)],
                            close_st,
                        );
                        if close_resp.on_hover_text("Close Lelo Stream").clicked() {
                            app.request_close_app(ctx);
                        }

                        // Maximize / Restore button (□ / ⧉)
                        let (max_r, max_resp) =
                            ui.allocate_exact_size(btn_size, egui::Sense::click());
                        let max_p = ui.painter_at(max_r);
                        if max_resp.hovered() {
                            max_p.rect_filled(max_r, 0.0, Color32::from_rgb(58, 62, 74));
                        }
                        let mc = max_r.center();
                        let mc_col = if max_resp.hovered() {
                            Color32::WHITE
                        } else {
                            Color32::from_rgb(206, 210, 220)
                        };
                        let mst = egui::Stroke::new(1.3_f32, mc_col);
                        if is_max {
                            let back = egui::Rect::from_center_size(
                                egui::Pos2::new(mc.x + 1.5, mc.y - 1.5),
                                egui::Vec2::splat(7.5),
                            );
                            let front = egui::Rect::from_center_size(
                                egui::Pos2::new(mc.x - 1.5, mc.y + 1.5),
                                egui::Vec2::splat(7.5),
                            );
                            max_p.rect_stroke(back, 0.5, mst, egui::StrokeKind::Middle);
                            max_p.rect_filled(front, 0.0, if max_resp.hovered() { Color32::from_rgb(58, 62, 74) } else { theme::menu_bg() });
                            max_p.rect_stroke(front, 0.5, mst, egui::StrokeKind::Middle);
                        } else {
                            let sq = egui::Rect::from_center_size(mc, egui::Vec2::splat(9.0));
                            max_p.rect_stroke(sq, 0.5, mst, egui::StrokeKind::Middle);
                        }
                        if max_resp
                            .on_hover_text(if is_max { "Restore" } else { "Maximize" })
                            .clicked()
                        {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_max));
                        }

                        // Minimize button (−)
                        let (min_r, min_resp) =
                            ui.allocate_exact_size(btn_size, egui::Sense::click());
                        let min_p = ui.painter_at(min_r);
                        if min_resp.hovered() {
                            min_p.rect_filled(min_r, 0.0, Color32::from_rgb(58, 62, 74));
                        }
                        let nc = min_r.center();
                        let n_col = if min_resp.hovered() {
                            Color32::WHITE
                        } else {
                            Color32::from_rgb(206, 210, 220)
                        };
                        min_p.line_segment(
                            [egui::Pos2::new(nc.x - 5.0, nc.y + 0.5), egui::Pos2::new(nc.x + 5.0, nc.y + 0.5)],
                            egui::Stroke::new(1.4_f32, n_col),
                        );
                        if min_resp.on_hover_text("Minimize").clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                        }
                        ui.add_space(6.0);
                    }

                    if app.output.is_streaming() {
                        badge(ui, "ON AIR", theme::live_red());
                    }
                    if app.output.is_recording() {
                        badge(ui, "REC", Color32::from_rgb(190, 35, 25));
                    }

                    // Remaining empty titlebar space lets user drag to move or double-click to maximize
                    #[cfg(not(target_os = "macos"))]
                    {
                        let rem = ui.available_width();
                        if rem > 24.0 {
                            let (drag_r, drag_resp) = ui.allocate_exact_size(
                                egui::Vec2::new(rem, 26.0),
                                egui::Sense::click_and_drag(),
                            );
                            let _ = drag_r;
                            if drag_resp.double_clicked() {
                                let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_max));
                            } else if drag_resp.drag_started() {
                                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                            }
                        }
                    }
                });
            });
        });
}

#[cfg(not(target_os = "macos"))]
fn draw_window_resize_handles(ctx: &egui::Context) {
    let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    if is_max {
        return;
    }
    let rect = ctx.screen_rect();
    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    let e = 5.0_f32;
    let left = pos.x - rect.left() < e;
    let right = rect.right() - pos.x < e;
    let top = pos.y - rect.top() < e;
    let bottom = rect.bottom() - pos.y < e;
    let dir = match (left, right, top, bottom) {
        (true, _, true, _) => Some(egui::ResizeDirection::NorthWest),
        (_, true, true, _) => Some(egui::ResizeDirection::NorthEast),
        (true, _, _, true) => Some(egui::ResizeDirection::SouthWest),
        (_, true, _, true) => Some(egui::ResizeDirection::SouthEast),
        (true, _, _, _) => Some(egui::ResizeDirection::West),
        (_, true, _, _) => Some(egui::ResizeDirection::East),
        (_, _, true, _) => Some(egui::ResizeDirection::North),
        (_, _, _, true) => Some(egui::ResizeDirection::South),
        _ => None,
    };
    if let Some(d) = dir {
        ctx.set_cursor_icon(match d {
            egui::ResizeDirection::NorthWest | egui::ResizeDirection::SouthEast => egui::CursorIcon::ResizeNwSe,
            egui::ResizeDirection::NorthEast | egui::ResizeDirection::SouthWest => egui::CursorIcon::ResizeNeSw,
            egui::ResizeDirection::West | egui::ResizeDirection::East => egui::CursorIcon::ResizeHorizontal,
            egui::ResizeDirection::North | egui::ResizeDirection::South => egui::CursorIcon::ResizeVertical,
        });
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(d));
        }
    }
}

fn badge(ui: &mut Ui, text: &str, bg: Color32) {
    egui::Frame::NONE
        .fill(bg)
        .corner_radius(2.0)
        .inner_margin(egui::Margin::symmetric(5, 1))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(10.0).strong().color(Color32::WHITE));
        });
}
