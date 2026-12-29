use crate::theme;
use egui::{Color32, RichText, Ui};
use std::collections::HashMap;
use uuid::Uuid;
use wc_core::{
    ConnectionDirection, ConnectionProfile, ConnectionState, IpVersion, ProtocolKind, RistProfile,
    SrtMode, TransportSecurity,
};
use wc_output::{
    ConnectionDiagnostic, HostProtocolCapability, ProtocolConnectionManager,
    probe_host_protocol_capabilities, test_protocol_connection,
};

pub struct ProtocolManagerUiState {
    pub show_window: bool,
    pub profiles: Vec<ConnectionProfile>,
    pub selected_idx: usize,
    pub show_matrix_tab: bool,
    pub host_caps: Vec<HostProtocolCapability>,
    pub diagnostics: HashMap<Uuid, ConnectionDiagnostic>,
    pub last_status: String,
}

impl Default for ProtocolManagerUiState {
    fn default() -> Self {
        Self::new()
    }
}

impl ProtocolManagerUiState {
    pub fn new() -> Self {
        Self {
            show_window: false,
            profiles: ConnectionProfile::load_all(),
            selected_idx: 0,
            show_matrix_tab: false,
            host_caps: probe_host_protocol_capabilities(),
            diagnostics: HashMap::new(),
            last_status: "Protocol Connection Manager ready".into(),
        }
    }
}

pub fn draw_protocol_manager_window(
    ui_state: &mut ProtocolManagerUiState,
    mgr: &ProtocolConnectionManager,
    ctx: &egui::Context,
    comp_w: u32,
    comp_h: u32,
    comp_fps: u32,
) {
    if !ui_state.show_window {
        return;
    }
    let mut open = ui_state.show_window;
    egui::Window::new("Professional Streaming Protocol & Connection Manager")
        .open(&mut open)
        .default_size([1060.0, 610.0])
        .resizable(true)
        .show(ctx, |ui| {
            // Top bar: View switch + Profile Save/Import/Export + Stop All
            ui.horizontal(|ui| {
                ui.selectable_value(&mut ui_state.show_matrix_tab, false, "Connections & Live Telemetry");
                ui.selectable_value(&mut ui_state.show_matrix_tab, true, "Host Protocol Capability Matrix (23)");
                ui.separator();
                ui.label(
                    RichText::new(format!("Active Connections: {}", mgr.active_count()))
                        .strong()
                        .color(if mgr.active_count() > 0 { theme::live_green() } else { theme::text_muted() }),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Stop All").clicked() {
                        mgr.stop_all();
                        ui_state.last_status = "Stopped all active protocol connections".into();
                    }
                    if ui.button("Save Profiles").clicked() {
                        match ConnectionProfile::save_all(&ui_state.profiles) {
                            Ok(()) => ui_state.last_status = "Saved connection profiles".into(),
                            Err(e) => ui_state.last_status = format!("Save failed: {e}"),
                        }
                    }
                    if ui.button("Export JSON").clicked() {
                        if let Some(p) = rfd::FileDialog::new().set_file_name("protocol_profiles.json").save_file() {
                            if let Ok(json) = serde_json::to_string_pretty(&ui_state.profiles) {
                                let _ = std::fs::write(&p, json);
                                ui_state.last_status = format!("Exported {} profiles", ui_state.profiles.len());
                            }
                        }
                    }
                    if ui.button("Import JSON").clicked() {
                        if let Some(p) = rfd::FileDialog::new().add_filter("Profiles JSON", &["json"]).pick_file() {
                            if let Ok(raw) = std::fs::read_to_string(&p) {
                                if let Ok(imported) = serde_json::from_str::<Vec<ConnectionProfile>>(&raw) {
                                    let c = imported.len();
                                    ui_state.profiles.extend(imported);
                                    let _ = ConnectionProfile::save_all(&ui_state.profiles);
                                    ui_state.last_status = format!("Imported {c} profiles");
                                }
                            }
                        }
                    }
                });
            });
            ui.label(RichText::new(&ui_state.last_status).size(10.5).color(theme::text_muted()));
            ui.separator();

            if ui_state.show_matrix_tab {
                draw_host_matrix(ui_state, ui);
            } else {
                draw_connections_split(ui_state, mgr, ui, comp_w, comp_h, comp_fps);
            }
        });
    ui_state.show_window = open;
}

fn draw_host_matrix(ui_state: &mut ProtocolManagerUiState, ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("Real Host-Probed Protocol Support (Ingest vs Output separated)").strong().color(theme::gold()));
        if ui.small_button("Re-Probe Host").clicked() {
            ui_state.host_caps = probe_host_protocol_capabilities();
        }
    });
    ui.separator();
    egui::ScrollArea::vertical().max_height(490.0).show(ui, |ui| {
        egui::Grid::new("proto_matrix_grid").striped(true).num_columns(5).show(ui, |ui| {
            ui.strong("Protocol");
            ui.strong("Ingest");
            ui.strong("Output");
            ui.strong("Engine / Adapter");
            ui.strong("Notes & Licensing");
            ui.end_row();
            for c in &ui_state.host_caps {
                ui.label(RichText::new(c.protocol.label()).strong());
                ui.label(
                    RichText::new(if c.ingest_available { "✓ Ready" } else { "—" })
                        .color(if c.ingest_available { theme::live_green() } else { theme::text_muted() }),
                );
                ui.label(
                    RichText::new(if c.output_available { "✓ Ready" } else { "—" })
                        .color(if c.output_available { theme::live_green() } else { theme::text_muted() }),
                );
                ui.label(c.backend);
                ui.label(RichText::new(&c.notes).size(10.5).color(theme::text_muted()));
                ui.end_row();
            }
        });
    });
}

fn draw_connections_split(
    ui_state: &mut ProtocolManagerUiState,
    mgr: &ProtocolConnectionManager,
    ui: &mut Ui,
    comp_w: u32,
    comp_h: u32,
    comp_fps: u32,
) {
    ui.columns(2, |cols| {
        // LEFT: Connection Profile List + Add / Remove + Live State Pills
        cols[0].horizontal(|ui| {
            egui::ComboBox::from_id_salt("add_proto_cb")
                .selected_text("+ Add Protocol Connection...")
                .width(230.0)
                .show_ui(ui, |ui| {
                    for &pk in ProtocolKind::all() {
                        if ui.button(format!("{}  [{}]", pk.label(), pk.category())).clicked() {
                            let dir = if pk.supports_output() {
                                ConnectionDirection::Output
                            } else {
                                ConnectionDirection::Ingest
                            };
                            ui_state.profiles.push(ConnectionProfile::new_default(pk, dir));
                            ui_state.selected_idx = ui_state.profiles.len().saturating_sub(1);
                        }
                    }
                });
            if ui_state.profiles.len() > 1 && ui.button("Delete").clicked() {
                let idx = ui_state.selected_idx.min(ui_state.profiles.len() - 1);
                let id = ui_state.profiles[idx].id;
                mgr.stop_connection(id);
                ui_state.profiles.remove(idx);
                ui_state.selected_idx = ui_state.selected_idx.min(ui_state.profiles.len().saturating_sub(1));
            }
        });
        cols[0].separator();

        egui::ScrollArea::vertical().id_salt("proto_list_scroll").max_height(460.0).show(&mut cols[0], |ui| {
            for (idx, p) in ui_state.profiles.iter().enumerate() {
                let st = mgr.stats_for(p.id);
                let state = st.state.unwrap_or(ConnectionState::Disconnected);
                let col = match &state {
                    ConnectionState::Connected => theme::live_green(),
                    ConnectionState::Connecting | ConnectionState::Reconnecting => theme::gold(),
                    ConnectionState::Unstable => Color32::from_rgb(245, 166, 35),
                    ConnectionState::Failed(_) => theme::live_red(),
                    ConnectionState::Disconnected => theme::text_muted(),
                };
                let sel = ui_state.selected_idx == idx;
                ui.horizontal(|ui| {
                    if ui.selectable_label(sel, RichText::new(&p.name).strong()).clicked() {
                        ui_state.selected_idx = idx;
                    }
                    ui.label(RichText::new(format!("[{:?}]", p.direction)).size(10.0).color(theme::gold()));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(state.label()).size(10.5).color(col));
                    });
                });
                ui.label(RichText::new(format!("{} · {:.0} kbps", p.url, st.bitrate_kbps)).size(9.5).color(theme::text_muted()));
                ui.separator();
            }
        });

        // RIGHT: Selected Connection Config, Test, Start/Stop, Live Stats & Logs
        let idx = ui_state.selected_idx.min(ui_state.profiles.len().saturating_sub(1));
        if let Some(prof) = ui_state.profiles.get_mut(idx) {
            let prof_id = prof.id;
            let running = mgr.is_running(prof_id);
            let stats = mgr.stats_for(prof_id);

            egui::ScrollArea::vertical().id_salt("proto_detail_scroll").max_height(500.0).show(&mut cols[1], |ui| {
                // Action Bar: Start/Stop + Test Connection
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new(if running { "■ Stop Connection" } else { "▶ Start Connection" })
                                .fill(if running { theme::live_red() } else { theme::gold() }),
                        )
                        .clicked()
                    {
                        if running {
                            mgr.stop_connection(prof_id);
                            ui_state.last_status = format!("Stopped '{}'", prof.name);
                        } else {
                            match mgr.start_connection(prof.clone(), comp_w, comp_h, comp_fps) {
                                Ok(()) => ui_state.last_status = format!("Started '{}'", prof.name),
                                Err(e) => ui_state.last_status = format!("Start failed: {e}"),
                            }
                        }
                    }
                    if ui.button("Test Connection").clicked() {
                        let diag = test_protocol_connection(prof);
                        ui_state.last_status = diag.summary.clone();
                        ui_state.diagnostics.insert(prof_id, diag);
                    }
                });

                if let Some(diag) = ui_state.diagnostics.get(&prof_id) {
                    ui.label(
                        RichText::new(&diag.summary)
                            .size(11.0)
                            .color(if diag.reachable { theme::live_green() } else { theme::live_red() }),
                    );
                }
                ui.separator();

                // Core Profile Fields
                ui.horizontal(|ui| {
                    ui.label("Name:");
                    ui.text_edit_singleline(&mut prof.name);
                });
                ui.horizontal(|ui| {
                    ui.label("Direction:");
                    ui.add_enabled(prof.protocol.supports_output(), egui::RadioButton::new(prof.direction == ConnectionDirection::Output, "Output"))
                        .clicked()
                        .then(|| prof.direction = ConnectionDirection::Output);
                    ui.add_enabled(prof.protocol.supports_ingest(), egui::RadioButton::new(prof.direction == ConnectionDirection::Ingest, "Ingest"))
                        .clicked()
                        .then(|| prof.direction = ConnectionDirection::Ingest);
                });
                ui.horizontal(|ui| {
                    ui.label("URL / Target:");
                    ui.add(egui::TextEdit::singleline(&mut prof.url).desired_width(340.0));
                });

                // Protocol-Specific Options
                match prof.protocol {
                    ProtocolKind::Rtmp | ProtocolKind::Rtmps => {
                        ui.horizontal(|ui| {
                            ui.label("Stream Key:");
                            ui.add(egui::TextEdit::singleline(&mut prof.stream_key).password(true).desired_width(260.0));
                        });
                        ui.horizontal(|ui| {
                            ui.label("User:");
                            ui.add(egui::TextEdit::singleline(&mut prof.username).desired_width(120.0));
                            ui.label("Pass:");
                            ui.add(egui::TextEdit::singleline(&mut prof.password).password(true).desired_width(120.0));
                        });
                    }
                    ProtocolKind::Srt => {
                        ui.horizontal(|ui| {
                            ui.label("SRT Mode:");
                            ui.selectable_value(&mut prof.srt_mode, SrtMode::Caller, "Caller");
                            ui.selectable_value(&mut prof.srt_mode, SrtMode::Listener, "Listener");
                            ui.selectable_value(&mut prof.srt_mode, SrtMode::Rendezvous, "Rendezvous");
                        });
                        ui.horizontal(|ui| {
                            ui.label("Stream ID:");
                            ui.text_edit_singleline(&mut prof.srt_stream_id);
                        });
                        ui.horizontal(|ui| {
                            ui.label("Passphrase:");
                            ui.add(egui::TextEdit::singleline(&mut prof.srt_passphrase).password(true).desired_width(180.0));
                            ui.add(egui::DragValue::new(&mut prof.srt_overhead_bw_pct).range(5..=100).prefix("Ohead ").suffix("%"));
                        });
                        ui.checkbox(&mut prof.srt_tlpktdrop, "Too-Late Packet Drop (TLPKTDROP)");
                    }
                    ProtocolKind::Rist => {
                        ui.horizontal(|ui| {
                            ui.label("RIST Profile:");
                            ui.selectable_value(&mut prof.rist_profile, RistProfile::Simple, "Simple");
                            ui.selectable_value(&mut prof.rist_profile, RistProfile::Main, "Main");
                        });
                        ui.horizontal(|ui| {
                            ui.label("AES Secret:");
                            ui.add(egui::TextEdit::singleline(&mut prof.rist_secret).password(true).desired_width(220.0));
                        });
                    }
                    ProtocolKind::WebRtc | ProtocolKind::Whip | ProtocolKind::Whep => {
                        ui.horizontal(|ui| {
                            ui.label("Bearer Token:");
                            ui.add(egui::TextEdit::singleline(&mut prof.bearer_token).password(true).desired_width(220.0));
                        });
                        ui.horizontal(|ui| {
                            ui.label("STUN:");
                            ui.text_edit_singleline(&mut prof.stun_server);
                        });
                        ui.horizontal(|ui| {
                            ui.label("TURN:");
                            ui.text_edit_singleline(&mut prof.turn_server);
                        });
                    }
                    ProtocolKind::Hls | ProtocolKind::LowLatencyHls | ProtocolKind::MpegDash => {
                        ui.horizontal(|ui| {
                            ui.add(egui::DragValue::new(&mut prof.segment_duration_secs).range(0.5..=10.0).prefix("Seg ").suffix("s"));
                            ui.add(egui::DragValue::new(&mut prof.playlist_size).range(3..=30).prefix("Window "));
                            ui.checkbox(&mut prof.abr_enabled, "ABR Multi-Rendition");
                        });
                    }
                    _ => {}
                }

                // Transport, Security, Latency, Bitrate & Auto-Reconnect
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut prof.latency_ms).range(10..=10000).prefix("Latency ").suffix(" ms"));
                    ui.add(egui::DragValue::new(&mut prof.video_bitrate_kbps).range(300..=50000).prefix("Video ").suffix(" kbps"));
                    ui.add(egui::DragValue::new(&mut prof.audio_bitrate_kbps).range(64..=512).prefix("Audio ").suffix(" kbps"));
                });
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt("proto_ip_cb")
                        .selected_text(format!("IP: {:?}", prof.ip_version))
                        .width(90.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut prof.ip_version, IpVersion::Auto, "Auto");
                            ui.selectable_value(&mut prof.ip_version, IpVersion::IPv4, "IPv4");
                            ui.selectable_value(&mut prof.ip_version, IpVersion::IPv6, "IPv6");
                        });
                    egui::ComboBox::from_id_salt("proto_sec_cb")
                        .selected_text(format!("Sec: {:?}", prof.security))
                        .width(120.0)
                        .show_ui(ui, |ui| {
                            for s in [
                                TransportSecurity::None,
                                TransportSecurity::Tls,
                                TransportSecurity::DtlsSrtp,
                                TransportSecurity::SrtAes128,
                                TransportSecurity::SrtAes256,
                                TransportSecurity::RistAes128,
                                TransportSecurity::RistAes256,
                                TransportSecurity::Quic,
                            ] {
                                ui.selectable_value(&mut prof.security, s, format!("{s:?}"));
                            }
                        });
                    ui.checkbox(&mut prof.auto_reconnect, "Auto-Reconnect");
                });

                // Live Statistics Telemetry Block
                ui.separator();
                ui.label(RichText::new("Live Connection Statistics").strong().color(theme::gold()));
                egui::Grid::new("proto_live_stats").num_columns(4).show(ui, |ui| {
                    ui.label("Bitrate:");
                    ui.monospace(format!("{:.0} kbps", stats.bitrate_kbps));
                    ui.label("Throughput:");
                    ui.monospace(format!("{:.2} Mbps", stats.throughput_mbps));
                    ui.end_row();
                    ui.label("Latency / RTT:");
                    ui.monospace(format!("{:.0} / {:.1} ms", stats.latency_ms, stats.rtt_ms));
                    ui.label("Loss / Jitter:");
                    ui.monospace(format!("{:.2}% / {:.1} ms", stats.packet_loss_pct, stats.jitter_ms));
                    ui.end_row();
                    ui.label("Duration:");
                    ui.monospace(theme::format_timecode(stats.duration_secs));
                    ui.label("Reconnects:");
                    ui.monospace(format!("{}", stats.reconnect_attempts));
                    ui.end_row();
                });

                if !stats.logs.is_empty() {
                    ui.separator();
                    ui.label(RichText::new("Connection Log").strong().size(11.0));
                    for line in stats.logs.iter().rev().take(8) {
                        ui.label(RichText::new(line).monospace().size(9.5).color(theme::text_muted()));
                    }
                }
            });
        }
    });
}
