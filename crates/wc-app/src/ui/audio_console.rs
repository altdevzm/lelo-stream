use crate::app::{DialogKind, WirecastApp};
use crate::theme;
use egui::{Color32, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2};
use uuid::Uuid;
use wc_audio::{ChannelMeter, evaluate_eq_response_db, linear_to_db};
use wc_core::{
    AudioEffectConfig, AudioEffectKind, AudioLayerProperties, AudioStemFormat, EqFilterType,
    default_parametric_eq_bands,
};

const BAND_COLORS: [Color32; 6] = [
    Color32::from_rgb(235, 96, 86),
    Color32::from_rgb(240, 178, 28),
    Color32::from_rgb(122, 212, 92),
    Color32::from_rgb(64, 200, 188),
    Color32::from_rgb(92, 152, 244),
    Color32::from_rgb(196, 118, 240),
];

const FREQ_MIN: f32 = 20.0;
const FREQ_MAX: f32 = 20_000.0;
const DB_RANGE: f32 = 18.0;

fn freq_to_x(freq: f32, rect: Rect) -> f32 {
    let t = (freq.clamp(FREQ_MIN, FREQ_MAX) / FREQ_MIN).ln() / (FREQ_MAX / FREQ_MIN).ln();
    rect.left() + t * rect.width()
}

fn x_to_freq(x: f32, rect: Rect) -> f32 {
    let t = ((x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
    FREQ_MIN * (FREQ_MAX / FREQ_MIN).powf(t)
}

fn db_to_y(db: f32, rect: Rect) -> f32 {
    let t = (db.clamp(-DB_RANGE, DB_RANGE) + DB_RANGE) / (2.0 * DB_RANGE);
    rect.bottom() - t * rect.height()
}

fn y_to_db(y: f32, rect: Rect) -> f32 {
    let t = ((rect.bottom() - y) / rect.height().max(1.0)).clamp(0.0, 1.0);
    (t * 2.0 - 1.0) * DB_RANGE
}

/// Complete Pro DAW Audio Mixing Console — shared by the persistent `Audio` workspace
/// and the pop-out `Audio Mixer (Ctrl+U)` window.
pub fn draw_pro_audio_console(app: &mut WirecastApp, ui: &mut Ui) {
    let meters = app.audio.meters_snapshot();
    let audio_outputs = app.cached_audio_outputs.clone();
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

    // Top console toolbar: Console Mode, Loudness target, Stem Recorder, Quick Add Sources
    egui::Frame::NONE
        .fill(Color32::from_rgb(35, 38, 46))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(24, 26, 32)))
        .inner_margin(egui::Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new("PRO AUDIO CONSOLE")
                        .font(theme::bold_font(11.0))
                        .color(theme::gold()),
                );
                ui.separator();

                let mode_lbl = if app.audio_console_compact {
                    "Compact"
                } else {
                    "Expanded"
                };
                if ui
                    .small_button(format!("View: {mode_lbl}"))
                    .on_hover_text("Toggle between Compact strips and Expanded EQ + Dynamics + FX rack")
                    .clicked()
                {
                    app.audio_console_compact = !app.audio_console_compact;
                }

                if ui.small_button("+ Add Mic / Audio").clicked() {
                    app.add_source_target_layer = 4;
                    app.add_source_target_shot = None;
                    app.add_source_category = "Audio Capture".into();
                    app.open_dialog(DialogKind::AddSource);
                }

                ui.separator();

                // Target LUFS selector (-14 Streaming, -16 Podcast, -23 EBU R128)
                ui.label(RichText::new("Target:").size(10.5).color(theme::text_muted()));
                for (lbl, val) in [("-14", -14.0_f32), ("-16", -16.0), ("-23", -23.0)] {
                    let active = (app.doc.master_audio.target_lufs - val).abs() < 0.5;
                    if ui.selectable_label(active, format!("{lbl} LUFS")).clicked() {
                        app.doc.master_audio.target_lufs = val;
                    }
                }
                if ui
                    .small_button("Reset LUFS")
                    .on_hover_text("Reset Integrated LUFS and Clip Counters")
                    .clicked()
                {
                    app.audio.reset_loudness();
                }

                ui.separator();

                // Multitrack Stem Recording controls
                egui::ComboBox::from_id_salt("stem_fmt_sel")
                    .width(120.0)
                    .selected_text(app.doc.master_audio.stem_format.label())
                    .show_ui(ui, |ui| {
                        for &fmt in AudioStemFormat::all() {
                            ui.selectable_value(
                                &mut app.doc.master_audio.stem_format,
                                fmt,
                                fmt.label(),
                            );
                        }
                    });
                let rec_on = app.audio.is_stem_recording();
                let tracks = app.audio.stem_track_count();
                let stem_btn = egui::Button::new(
                    RichText::new(if rec_on {
                        format!("■ Stop Stems ({tracks})")
                    } else {
                        "● Record Stems".into()
                    })
                    .size(11.0)
                    .color(if rec_on { Color32::WHITE } else { theme::text_primary() }),
                )
                .fill(if rec_on {
                    theme::live_red()
                } else {
                    Color32::from_rgb(52, 56, 66)
                });
                if ui
                    .add(stem_btn)
                    .on_hover_text("Record isolated WAV/FLAC stems for every channel, bus, and Master Mix")
                    .clicked()
                {
                    app.cmd_toggle_stem_recording();
                }

                // Right-aligned live engine health
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let l = meters.loudness;
                    ui.label(
                        RichText::new(format!(
                            "{} Hz · {} smp · DSP {:.1}%",
                            l.sample_rate, l.buffer_size_frames, l.dsp_load_pct
                        ))
                        .monospace()
                        .size(10.0)
                        .color(theme::text_muted()),
                    );
                });
            });
        });

    let avail_h = (ui.available_height() - 4.0).max(160.0);

    // Main horizontal layout: [Channel Strips + Buses] | [Selected Channel EQ / Dynamics / FX] | [Master & LUFS]
    ui.horizontal_top(|ui| {
        let master_w = 248.0;
        let detail_w = if app.audio_console_compact { 0.0 } else { 370.0 };
        let strips_w = (ui.available_width() - master_w - detail_w - 20.0).max(200.0);

        // 1. LEFT: Vertical Channel Strips + Subgroups + Aux Buses
        ui.vertical(|ui| {
            ui.set_width(strips_w);
            ui.set_min_height(avail_h);

            egui::ScrollArea::horizontal()
                .id_salt("pro_audio_strips_hscroll")
                .max_height(avail_h)
                .show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        let mut channel_ids: Vec<Uuid> = Vec::new();

                        for ml in &mut app.doc.master_layers {
                            let live_id = ml.live_shot_id;
                            for shot in &mut ml.shots {
                                let is_live = live_id == Some(shot.id);
                                for layer in &mut shot.layers {
                                    if !layer.source.has_audio() {
                                        continue;
                                    }
                                    channel_ids.push(layer.id);
                                    let selected = app.audio_selected_layer_id == Some(layer.id);
                                    let m = meters
                                        .channels
                                        .get(&layer.id)
                                        .copied()
                                        .unwrap_or_default();
                                    let clicked = draw_channel_strip(
                                        ui,
                                        layer.id,
                                        &layer.name,
                                        is_live,
                                        selected,
                                        &mut layer.audio,
                                        m,
                                        &subgroups_meta,
                                        avail_h - 14.0,
                                    );
                                    if clicked {
                                        app.audio_selected_layer_id = Some(layer.id);
                                    }
                                }
                            }
                        }

                        // Auto-select first channel if none selected or stale
                        if !channel_ids.is_empty()
                            && !app
                                .audio_selected_layer_id
                                .is_some_and(|id| channel_ids.contains(&id))
                        {
                            app.audio_selected_layer_id = Some(channel_ids[0]);
                        }

                        if channel_ids.is_empty() {
                            egui::Frame::NONE
                                .fill(Color32::from_rgb(38, 41, 49))
                                .stroke(Stroke::new(1.0_f32, theme::border_color()))
                                .corner_radius(3.0)
                                .inner_margin(egui::Margin::same(12))
                                .show(ui, |ui| {
                                    ui.set_width(220.0);
                                    ui.label(
                                        RichText::new("No audio channels in project yet.")
                                            .color(theme::text_muted()),
                                    );
                                    ui.label(
                                        RichText::new("Add a microphone, video file, or 1 kHz calibration tone to begin mixing.")
                                            .size(10.5)
                                            .color(theme::text_muted()),
                                    );
                                });
                        }

                        // Subgroups
                        for (idx, sg) in app.doc.master_audio.subgroups.iter_mut().enumerate() {
                            let m = meters
                                .subgroup_meters
                                .get(idx)
                                .copied()
                                .unwrap_or_default();
                            draw_bus_strip(ui, "SUB", sg, m, avail_h - 14.0);
                        }

                        // Aux Buses
                        for (idx, aux) in app.doc.master_audio.aux_buses.iter_mut().enumerate() {
                            let m = meters.aux_meters.get(idx).copied().unwrap_or_default();
                            draw_bus_strip(ui, "AUX", aux, m, avail_h - 14.0);
                        }
                    });
                });
        });

        // 2. CENTER: Selected Channel Parametric EQ Graph + Dynamics + Aux Sends + 16-Effect FX Rack
        if !app.audio_console_compact {
            ui.separator();
            ui.vertical(|ui| {
                ui.set_width(detail_w);
                ui.set_min_height(avail_h);

                let sel_id = app.audio_selected_layer_id;
                let mut found = false;
                if let Some(target_id) = sel_id {
                    let sel_meter = meters
                        .channels
                        .get(&target_id)
                        .copied()
                        .unwrap_or_default();
                    'outer: for ml in &mut app.doc.master_layers {
                        for shot in &mut ml.shots {
                            for layer in &mut shot.layers {
                                if layer.id == target_id {
                                    found = true;
                                    egui::ScrollArea::vertical()
                                        .id_salt("pro_audio_detail_vscroll")
                                        .max_height(avail_h - 4.0)
                                        .show(ui, |ui| {
                                            draw_selected_channel_dsp(
                                                ui,
                                                &layer.name,
                                                &mut layer.audio,
                                                sel_meter,
                                                &subgroups_meta,
                                                &aux_meta,
                                            );
                                        });
                                    break 'outer;
                                }
                            }
                        }
                    }
                }
                if !found {
                    ui.vertical_centered(|ui| {
                        ui.add_space(40.0);
                        ui.label(
                            RichText::new("Select an audio channel strip to edit EQ, Dynamics & FX")
                                .color(theme::text_muted()),
                        );
                    });
                }
            });
        }

        ui.separator();

        // 3. RIGHT: Master Output, Preview/Live Faders, EBU R128 LUFS & Monitoring
        ui.vertical(|ui| {
            ui.set_width(master_w);
            egui::ScrollArea::vertical()
                .id_salt("pro_audio_master_vscroll")
                .max_height(avail_h - 4.0)
                .show(ui, |ui| {
                    draw_master_and_loudness_section(app, ui, &meters, &audio_outputs);
                });
        });
    });
}

#[allow(clippy::too_many_arguments)]
fn draw_channel_strip(
    ui: &mut Ui,
    layer_id: Uuid,
    name: &str,
    is_live: bool,
    selected: bool,
    props: &mut AudioLayerProperties,
    meter: ChannelMeter,
    subgroups: &[String],
    max_h: f32,
) -> bool {
    let mut clicked = false;
    let accent = Color32::from_rgb(
        props.channel_color[0],
        props.channel_color[1],
        props.channel_color[2],
    );
    let border = if selected {
        theme::gold()
    } else if is_live {
        theme::live_red()
    } else {
        theme::border_color()
    };

    egui::Frame::NONE
        .fill(if selected {
            Color32::from_rgb(46, 50, 60)
        } else {
            theme::mixer_channel_bg()
        })
        .stroke(Stroke::new(if selected { 1.5_f32 } else { 1.0_f32 }, border))
        .corner_radius(3.0)
        .inner_margin(egui::Margin::symmetric(5, 4))
        .show(ui, |ui| {
            ui.set_width(108.0);
            ui.push_id(layer_id, |ui| {
                // Top color strip + clickable title
                let (bar, resp) = ui.allocate_exact_size(Vec2::new(108.0, 4.0), Sense::click());
                ui.painter_at(bar).rect_filled(bar, 1.0, accent);
                if resp.clicked() {
                    clicked = true;
                }

                let title_resp = ui.add(
                    egui::Label::new(
                        RichText::new(name)
                            .strong()
                            .size(10.5)
                            .color(if selected { theme::gold() } else { theme::text_primary() }),
                    )
                    .truncate()
                    .sense(Sense::click()),
                );
                if title_resp.clicked() {
                    clicked = true;
                }

                // Input Gain + Phase Invert + HPF quick toggles
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                    ui.add(
                        egui::DragValue::new(&mut props.input_gain_db)
                            .range(-24.0..=24.0)
                            .speed(0.2)
                            .suffix("dB"),
                    )
                    .on_hover_text("Input Trim Gain (-24 to +24 dB)");
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Ø").size(9.5))
                                .fill(if props.phase_invert {
                                    theme::gold()
                                } else {
                                    Color32::from_rgb(52, 56, 66)
                                })
                                .min_size(Vec2::new(18.0, 16.0)),
                        )
                        .on_hover_text("Invert Phase (180°)")
                        .clicked()
                    {
                        props.phase_invert = !props.phase_invert;
                    }
                    if ui
                        .add(
                            egui::Button::new(RichText::new("HP").size(8.5))
                                .fill(if props.hpf_enabled {
                                    Color32::from_rgb(64, 152, 224)
                                } else {
                                    Color32::from_rgb(52, 56, 66)
                                })
                                .min_size(Vec2::new(22.0, 16.0)),
                        )
                        .on_hover_text("High-Pass Filter")
                        .clicked()
                    {
                        props.hpf_enabled = !props.hpf_enabled;
                    }
                });

                // Compact DSP indicator pills (EQ / GATE / COMP)
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                    for (lbl, flag) in [
                        ("EQ", &mut props.eq_enabled),
                        ("GT", &mut props.gate_enabled),
                        ("CP", &mut props.comp_enabled),
                        ("LM", &mut props.limiter_enabled),
                    ] {
                        let on = *flag;
                        if ui
                            .add(
                                egui::Button::new(RichText::new(lbl).size(8.5).color(if on {
                                    Color32::from_rgb(20, 22, 28)
                                } else {
                                    theme::text_muted()
                                }))
                                .fill(if on {
                                    theme::gold()
                                } else {
                                    Color32::from_rgb(48, 52, 62)
                                })
                                .min_size(Vec2::new(24.0, 15.0)),
                            )
                            .clicked()
                        {
                            *flag = !on;
                            clicked = true;
                        }
                    }
                });

                // Meter + Fader + Amber Gain Reduction bar + Clip LED
                let meter_h = (max_h - 148.0).clamp(72.0, 160.0);
                ui.horizontal(|ui| {
                    theme::draw_vertical_audio_meter_strip(
                        ui,
                        meter_h,
                        meter.left_db,
                        meter.right_db,
                        &mut props.volume,
                        -48.0,
                    );
                    // Vertical Gain Reduction meter (amber, top-down) + Clip LED
                    let (gr_rect, _) =
                        ui.allocate_exact_size(Vec2::new(10.0, meter_h), Sense::hover());
                    let p = ui.painter_at(gr_rect);
                    p.rect_filled(gr_rect, 1.0, Color32::from_rgb(22, 24, 30));
                    let gr_frac = (-meter.gain_reduction_db / 24.0).clamp(0.0, 1.0);
                    if gr_frac > 0.01 {
                        let bar = Rect::from_min_max(
                            gr_rect.left_top(),
                            Pos2::new(gr_rect.right(), gr_rect.top() + gr_rect.height() * gr_frac),
                        );
                        p.rect_filled(bar, 1.0, Color32::from_rgb(240, 156, 28));
                    }
                    // Clip LED at top
                    if meter.clipped || meter.clip_count > 0 {
                        let led = Rect::from_min_size(gr_rect.left_top(), Vec2::new(10.0, 5.0));
                        p.rect_filled(led, 1.0, theme::live_red());
                    }

                    // Live numeric dB + GR readout
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(format!("{:.0}dB", linear_to_db(props.volume)))
                                .monospace()
                                .size(9.0),
                        );
                        ui.label(
                            RichText::new(format!("R:{:.0}", meter.rms_db))
                                .monospace()
                                .size(8.5)
                                .color(theme::text_muted()),
                        );
                        if meter.gain_reduction_db < -0.2 {
                            ui.label(
                                RichText::new(format!("{:.1}", meter.gain_reduction_db))
                                    .monospace()
                                    .size(8.5)
                                    .color(Color32::from_rgb(240, 156, 28)),
                            );
                        }
                    });
                });

                // Pan slider
                ui.spacing_mut().slider_width = 76.0;
                ui.add(
                    egui::Slider::new(&mut props.pan, -1.0..=1.0)
                        .show_value(false)
                        .text("P"),
                )
                .on_hover_text(format!("Pan: {:.0}%", props.pan * 100.0));

                // Mute / Solo / PFL / Monitor buttons
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                    if ui
                        .add(
                            egui::Button::new(RichText::new("M").size(9.5))
                                .fill(if props.muted {
                                    theme::live_red()
                                } else {
                                    Color32::from_rgb(56, 60, 70)
                                })
                                .min_size(Vec2::new(22.0, 18.0)),
                        )
                        .clicked()
                    {
                        props.muted = !props.muted;
                    }
                    if ui
                        .add(
                            egui::Button::new(RichText::new("S").size(9.5))
                                .fill(if props.solo {
                                    theme::gold()
                                } else {
                                    Color32::from_rgb(56, 60, 70)
                                })
                                .min_size(Vec2::new(22.0, 18.0)),
                        )
                        .clicked()
                    {
                        props.solo = !props.solo;
                    }
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(if props.pfl_solo { "PFL" } else { "AFL" }).size(8.0),
                            )
                            .fill(if props.pfl_solo {
                                Color32::from_rgb(64, 152, 224)
                            } else {
                                Color32::from_rgb(48, 52, 62)
                            })
                            .min_size(Vec2::new(28.0, 18.0)),
                        )
                        .on_hover_text("Toggle Pre-Fader Listen (PFL) vs Post-Fader Listen (AFL)")
                        .clicked()
                    {
                        props.pfl_solo = !props.pfl_solo;
                    }
                    if ui
                        .add(
                            egui::Button::new(RichText::new("🎧").size(9.5))
                                .fill(if props.monitor {
                                    theme::gold()
                                } else {
                                    Color32::from_rgb(56, 60, 70)
                                })
                                .min_size(Vec2::new(22.0, 18.0)),
                        )
                        .on_hover_text("Monitor Channel")
                        .clicked()
                    {
                        props.monitor = !props.monitor;
                    }
                });

                // Direct bus routing pill
                let route_lbl = match props.subgroup_index {
                    Some(i) => subgroups
                        .get(i)
                        .map(|s| s.as_str())
                        .unwrap_or("Subgroup"),
                    None if props.route_main => "→ Main",
                    None => "Unassigned",
                };
                if ui
                    .add(
                        egui::Label::new(
                            RichText::new(route_lbl)
                                .size(9.0)
                                .color(Color32::from_rgb(138, 178, 224)),
                        )
                        .truncate()
                        .sense(Sense::click()),
                    )
                    .clicked()
                {
                    clicked = true;
                }
            });
        });
    clicked
}

fn draw_bus_strip(
    ui: &mut Ui,
    tag: &str,
    bus: &mut wc_core::AudioBusConfig,
    meter: ChannelMeter,
    max_h: f32,
) {
    let accent = Color32::from_rgb(bus.color[0], bus.color[1], bus.color[2]);
    egui::Frame::NONE
        .fill(Color32::from_rgb(34, 37, 45))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(68, 74, 88)))
        .corner_radius(3.0)
        .inner_margin(egui::Margin::symmetric(5, 4))
        .show(ui, |ui| {
            ui.set_width(82.0);
            ui.push_id(bus.id, |ui| {
                let (bar, _) = ui.allocate_exact_size(Vec2::new(82.0, 4.0), Sense::hover());
                ui.painter_at(bar).rect_filled(bar, 1.0, accent);
                ui.label(
                    RichText::new(format!("{tag} · {}", bus.name))
                        .size(9.5)
                        .strong()
                        .color(accent),
                );
                let meter_h = (max_h - 108.0).clamp(72.0, 160.0);
                theme::draw_vertical_audio_meter_strip(
                    ui,
                    meter_h,
                    meter.left_db,
                    meter.right_db,
                    &mut bus.volume,
                    -48.0,
                );
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new(RichText::new("M").size(9.5))
                                .fill(if bus.muted {
                                    theme::live_red()
                                } else {
                                    Color32::from_rgb(54, 58, 68)
                                })
                                .min_size(Vec2::new(24.0, 18.0)),
                        )
                        .clicked()
                    {
                        bus.muted = !bus.muted;
                    }
                    ui.checkbox(&mut bus.route_to_main, RichText::new("Main").size(9.0));
                });
            });
        });
}

pub fn draw_selected_channel_dsp(
    ui: &mut Ui,
    name: &str,
    props: &mut AudioLayerProperties,
    meter: ChannelMeter,
    subgroups: &[String],
    aux_buses: &[String],
) {
    if props.eq_bands.is_empty() {
        props.eq_bands = default_parametric_eq_bands();
    }

    ui.add(
        egui::Label::new(
            RichText::new(format!("CHANNEL STRIP: {name}"))
                .font(theme::bold_font(11.5))
                .color(theme::gold()),
        )
        .truncate(),
    );
    ui.horizontal(|ui| {
        ui.checkbox(&mut props.eq_enabled, "EQ On");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button("Reset EQ").clicked() {
                props.eq_bands = default_parametric_eq_bands();
            }
        });
    });

    // 1. Interactive 6-Band Parametric EQ Graph (drag points directly to adjust Freq & Gain!)
    draw_interactive_eq_graph(ui, props);

    // HPF / LPF + compact band fine controls
    ui.horizontal(|ui| {
        ui.checkbox(&mut props.hpf_enabled, "HPF");
        ui.add_enabled(
            props.hpf_enabled,
            egui::DragValue::new(&mut props.hpf_freq_hz)
                .range(20.0..=500.0)
                .speed(2.0)
                .suffix(" Hz"),
        );
        ui.separator();
        ui.checkbox(&mut props.lpf_enabled, "LPF");
        ui.add_enabled(
            props.lpf_enabled,
            egui::DragValue::new(&mut props.lpf_freq_hz)
                .range(2000.0..=20000.0)
                .speed(50.0)
                .suffix(" Hz"),
        );
    });

    egui::CollapsingHeader::new("EQ Band Precision Controls (6-Band)")
        .default_open(false)
        .show(ui, |ui| {
            for (i, band) in props.eq_bands.iter_mut().enumerate() {
                let col = BAND_COLORS[i % BAND_COLORS.len()];
                ui.horizontal(|ui| {
                    ui.checkbox(&mut band.enabled, RichText::new(format!("B{}", i + 1)).color(col));
                    egui::ComboBox::from_id_salt(("eq_type", i))
                        .width(68.0)
                        .selected_text(band.filter_type.label())
                        .show_ui(ui, |ui| {
                            for ft in [
                                EqFilterType::LowShelf,
                                EqFilterType::Bell,
                                EqFilterType::HighShelf,
                                EqFilterType::HighPass,
                                EqFilterType::LowPass,
                            ] {
                                ui.selectable_value(&mut band.filter_type, ft, ft.label());
                            }
                        });
                    ui.add(
                        egui::DragValue::new(&mut band.freq_hz)
                            .range(20.0..=20000.0)
                            .speed(10.0)
                            .suffix("Hz"),
                    );
                    ui.add(
                        egui::DragValue::new(&mut band.gain_db)
                            .range(-18.0..=18.0)
                            .speed(0.2)
                            .suffix("dB"),
                    );
                    ui.add(
                        egui::DragValue::new(&mut band.q)
                            .range(0.3..=12.0)
                            .speed(0.05)
                            .prefix("Q:"),
                    );
                });
            }
        });

    ui.separator();

    // 2. Dynamics Section (Noise Gate / Expander, Soft-Knee Compressor + GR, De-Esser, Limiter)
    egui::CollapsingHeader::new(format!(
        "Dynamics (Gate · Comp · De-Esser · Limiter)   GR: {:.1} dB",
        meter.gain_reduction_db
    ))
    .default_open(true)
    .show(ui, |ui| {
        ui.spacing_mut().slider_width = 110.0;
        ui.horizontal(|ui| {
            ui.checkbox(&mut props.gate_enabled, RichText::new("Noise Gate / Expander").strong());
            if props.gate_enabled {
                ui.add(egui::DragValue::new(&mut props.gate_threshold_db).range(-80.0..=-5.0).suffix(" dB"));
                ui.add(egui::DragValue::new(&mut props.gate_ratio).range(1.0..=20.0).speed(0.1).suffix(":1"));
            }
        });
        ui.horizontal(|ui| {
            ui.checkbox(&mut props.comp_enabled, RichText::new("Compressor").strong());
            if props.comp_enabled {
                ui.add(egui::DragValue::new(&mut props.comp_threshold_db).range(-60.0..=0.0).suffix(" dB"));
                ui.add(egui::DragValue::new(&mut props.comp_ratio).range(1.0..=20.0).speed(0.1).suffix(":1"));
                ui.add(egui::DragValue::new(&mut props.comp_makeup_db).range(-6.0..=24.0).speed(0.2).prefix("+").suffix("dB"));
            }
        });
        if props.comp_enabled {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Atk:").size(10.0));
                ui.add(egui::DragValue::new(&mut props.comp_attack_ms).range(0.5..=200.0).suffix("ms"));
                ui.label(RichText::new("Rel:").size(10.0));
                ui.add(egui::DragValue::new(&mut props.comp_release_ms).range(10.0..=1000.0).suffix("ms"));
                ui.label(RichText::new("Knee:").size(10.0));
                ui.add(egui::DragValue::new(&mut props.comp_knee_db).range(0.0..=24.0).suffix("dB"));
            });
        }
        ui.horizontal(|ui| {
            ui.checkbox(&mut props.deesser_enabled, "De-Esser");
            if props.deesser_enabled {
                ui.add(egui::DragValue::new(&mut props.deesser_freq_hz).range(3000.0..=11000.0).speed(50.0).suffix("Hz"));
                ui.add(egui::DragValue::new(&mut props.deesser_threshold_db).range(-48.0..=0.0).suffix("dB"));
            }
            ui.separator();
            ui.checkbox(&mut props.limiter_enabled, "Limiter");
            if props.limiter_enabled {
                ui.add(egui::DragValue::new(&mut props.limiter_ceiling_db).range(-12.0..=0.0).speed(0.1).suffix("dB"));
            }
        });
    });

    // 3. Routing & Pre/Post Aux Sends
    egui::CollapsingHeader::new("Bus Routing & Aux Sends")
        .default_open(false)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.checkbox(&mut props.route_main, "Main Mix");
                ui.checkbox(&mut props.route_stream, "Stream");
                ui.checkbox(&mut props.route_record, "Stem Rec");
                ui.checkbox(&mut props.ducking_trigger, "Duck Trig");
                ui.checkbox(&mut props.duck_on_speech, "Auto-Duck");
            });
            ui.horizontal(|ui| {
                ui.label("Subgroup:");
                let cur_sg = match props.subgroup_index {
                    Some(i) => subgroups.get(i).cloned().unwrap_or_else(|| "None".into()),
                    None => "Direct to Main".into(),
                };
                egui::ComboBox::from_id_salt("ch_subgroup_sel")
                    .selected_text(cur_sg)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut props.subgroup_index, None, "Direct to Main");
                        for (i, sg_name) in subgroups.iter().enumerate() {
                            ui.selectable_value(&mut props.subgroup_index, Some(i), sg_name);
                        }
                    });
            });
            for send in &mut props.aux_sends {
                let aux_lbl = aux_buses
                    .get(send.aux_index)
                    .map(|s| s.as_str())
                    .unwrap_or("Aux");
                ui.horizontal(|ui| {
                    ui.checkbox(&mut send.enabled, aux_lbl);
                    ui.checkbox(&mut send.pre_fader, "Pre");
                    ui.add(
                        egui::Slider::new(&mut send.level_db, -60.0..=6.0)
                            .suffix(" dB"),
                    );
                });
            }
        });

    // 4. Modular Native Rust FX Rack (16 Built-in Effects)
    egui::CollapsingHeader::new(format!("Insert FX Rack ({} active)", props.fx_rack.len()))
        .default_open(true)
        .show(ui, |ui| {
            egui::ComboBox::from_id_salt("pro_add_fx_cb")
                .width(170.0)
                .selected_text("+ Add Native Effect...")
                .show_ui(ui, |ui| {
                    for &fx_name in AudioEffectConfig::all_builtin_names() {
                        if ui.button(fx_name).clicked() {
                            props.fx_rack.push(AudioEffectConfig::default_of(fx_name));
                        }
                    }
                });

            let mut rm_idx = None;
            for (idx, fx) in props.fx_rack.iter_mut().enumerate() {
                let fx_name = fx.name();
                ui.horizontal(|ui| {
                    ui.checkbox(&mut fx.enabled, RichText::new(fx_name).strong().size(10.5));
                    if ui.small_button("✕").clicked() {
                        rm_idx = Some(idx);
                    }
                });
                if fx.enabled {
                    draw_audio_fx_params(ui, &mut fx.kind);
                }
            }
            if let Some(i) = rm_idx {
                props.fx_rack.remove(i);
            }
        });
}

/// Interactive Parametric EQ Frequency Response Graph (20 Hz - 20 kHz, -18 to +18 dB)
/// Users can drag any of the 6 color-coded band nodes directly and hear the biquads respond in real time!
fn draw_interactive_eq_graph(ui: &mut Ui, props: &mut AudioLayerProperties) {
    let w = ui.available_width().max(260.0);
    let h = 112.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    let p = ui.painter_at(rect);

    p.rect_filled(rect, 3.0, Color32::from_rgb(20, 22, 28));
    p.rect_stroke(
        rect,
        3.0,
        Stroke::new(1.0_f32, Color32::from_rgb(62, 66, 78)),
        StrokeKind::Inside,
    );

    // Log-frequency grid lines
    for &(f, lbl) in &[
        (50.0, "50"),
        (100.0, "100"),
        (250.0, "250"),
        (1000.0, "1k"),
        (4000.0, "4k"),
        (10000.0, "10k"),
    ] {
        let x = freq_to_x(f, rect);
        p.line_segment(
            [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
            Stroke::new(0.6_f32, Color32::from_rgb(40, 44, 54)),
        );
        p.text(
            Pos2::new(x + 2.0, rect.bottom() - 3.0),
            egui::Align2::LEFT_BOTTOM,
            lbl,
            egui::FontId::proportional(8.5),
            Color32::from_rgb(104, 108, 122),
        );
    }

    // dB horizontal lines (-12, 0, +12)
    for &db in &[-12.0_f32, 0.0, 12.0] {
        let y = db_to_y(db, rect);
        let col = if db == 0.0 {
            Color32::from_rgb(76, 82, 96)
        } else {
            Color32::from_rgb(38, 42, 52)
        };
        p.line_segment([Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)], Stroke::new(0.8_f32, col));
    }

    // Combined real biquad magnitude curve (96 log-spaced sample points)
    let samples = 96usize;
    let mut pts = Vec::with_capacity(samples);
    for i in 0..samples {
        let frac = i as f32 / (samples - 1) as f32;
        let freq = FREQ_MIN * (FREQ_MAX / FREQ_MIN).powf(frac);
        let db = evaluate_eq_response_db(
            props.hpf_enabled,
            props.hpf_freq_hz,
            props.lpf_enabled,
            props.lpf_freq_hz,
            props.eq_enabled,
            &props.eq_bands,
            freq,
        );
        pts.push(Pos2::new(freq_to_x(freq, rect), db_to_y(db, rect)));
    }
    let curve_col = if props.eq_enabled || props.hpf_enabled || props.lpf_enabled {
        theme::gold()
    } else {
        Color32::from_rgb(102, 106, 118)
    };
    p.add(egui::Shape::line(pts, Stroke::new(1.8_f32, curve_col)));

    // Draggable EQ Band Nodes
    for (idx, band) in props.eq_bands.iter_mut().enumerate() {
        let col = BAND_COLORS[idx % BAND_COLORS.len()];
        let cx = freq_to_x(band.freq_hz, rect);
        let cy = db_to_y(band.gain_db, rect);
        let handle_rect = Rect::from_center_size(Pos2::new(cx, cy), Vec2::splat(16.0));
        let resp = ui.interact(handle_rect, ui.id().with(("eq_node", idx)), Sense::drag());
        if resp.dragged() {
            if let Some(pos) = resp.interact_pointer_pos() {
                band.freq_hz = x_to_freq(pos.x, rect).clamp(20.0, 20_000.0);
                band.gain_db = y_to_db(pos.y, rect).clamp(-18.0, 18.0);
                props.eq_enabled = true;
                band.enabled = true;
            }
        }
        let r = if resp.hovered() || resp.dragged() { 6.5 } else { 5.0 };
        let fill = if band.enabled { col } else { Color32::from_rgb(76, 80, 90) };
        p.circle_filled(Pos2::new(cx, cy), r, fill);
        p.circle_stroke(Pos2::new(cx, cy), r, Stroke::new(1.0_f32, Color32::WHITE));
        p.text(
            Pos2::new(cx, cy),
            egui::Align2::CENTER_CENTER,
            format!("{}", idx + 1),
            egui::FontId::proportional(8.0),
            Color32::from_rgb(16, 18, 24),
        );
        resp.on_hover_text(format!(
            "Band {} ({}) — {:.0} Hz, {:+.1} dB, Q {:.2}\nDrag to adjust",
            idx + 1,
            band.filter_type.label(),
            band.freq_hz,
            band.gain_db,
            band.q
        ));
    }
}

fn draw_master_and_loudness_section(
    app: &mut WirecastApp,
    ui: &mut Ui,
    meters: &wc_audio::AudioMetersSnapshot,
    audio_outputs: &[wc_media::AudioDeviceInfo],
) {
    ui.label(
        RichText::new("MASTER & EBU R128 LOUDNESS")
            .font(theme::bold_font(11.0))
            .color(theme::gold()),
    );

    // EBU R128 Loudness Readout Card
    let l = meters.loudness;
    let target = app.doc.master_audio.target_lufs;
    let hot = l.short_term_lufs > target + 2.0 || l.true_peak_db > -1.0;
    egui::Frame::NONE
        .fill(Color32::from_rgb(24, 27, 34))
        .stroke(Stroke::new(
            1.0_f32,
            if hot { theme::live_red() } else { theme::border_color() },
        ))
        .corner_radius(3.0)
        .inner_margin(egui::Margin::same(6))
        .show(ui, |ui| {
            egui::Grid::new("lufs_grid")
                .num_columns(2)
                .spacing([12.0, 2.0])
                .show(ui, |ui| {
                    ui.label(RichText::new("Momentary:").size(10.0).color(theme::text_muted()));
                    ui.label(
                        RichText::new(format!("{:.1} LUFS", l.momentary_lufs))
                            .monospace()
                            .size(10.5)
                            .color(theme::live_green()),
                    );
                    ui.end_row();

                    ui.label(RichText::new("Short-Term:").size(10.0).color(theme::text_muted()));
                    ui.label(
                        RichText::new(format!("{:.1} LUFS", l.short_term_lufs))
                            .monospace()
                            .size(10.5)
                            .color(if hot { theme::live_red() } else { theme::gold() }),
                    );
                    ui.end_row();

                    ui.label(RichText::new("Integrated:").size(10.0).color(theme::text_muted()));
                    ui.label(
                        RichText::new(format!("{:.1} LUFS", l.integrated_lufs))
                            .monospace()
                            .size(10.5)
                            .strong(),
                    );
                    ui.end_row();

                    ui.label(RichText::new("True Peak:").size(10.0).color(theme::text_muted()));
                    ui.label(
                        RichText::new(format!("{:.1} dBTP  (Clips: {})", l.true_peak_db, l.clip_count))
                            .monospace()
                            .size(10.0)
                            .color(if l.true_peak_db > -1.0 || l.clip_count > 0 {
                                theme::live_red()
                            } else {
                                theme::text_primary()
                            }),
                    );
                    ui.end_row();
                });
        });

    ui.add_space(4.0);

    // Preview + Master Faders side by side
    egui::Frame::NONE
        .fill(theme::main_bg())
        .stroke(Stroke::new(1.0_f32, theme::border_color()))
        .corner_radius(3.0)
        .inner_margin(egui::Margin::same(6))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("Preview").size(10.5).color(theme::gold()));
                    theme::draw_vertical_audio_meter_strip(
                        ui,
                        120.0,
                        meters.preview_meter.left_db,
                        meters.preview_meter.right_db,
                        &mut app.doc.master_audio.preview_volume,
                        -48.0,
                    );
                    let pmon = app.doc.master_audio.preview_monitor_on;
                    if ui
                        .add(egui::Button::new("🎧").fill(if pmon {
                            theme::gold()
                        } else {
                            Color32::from_rgb(56, 60, 70)
                        }))
                        .clicked()
                    {
                        app.doc.master_audio.preview_monitor_on = !pmon;
                    }
                });
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new("Live Master").size(10.5).color(theme::live_red()));
                    theme::draw_vertical_audio_meter_strip(
                        ui,
                        120.0,
                        meters.master_meter.left_db,
                        meters.master_meter.right_db,
                        &mut app.doc.master_audio.master_volume,
                        -48.0,
                    );
                    ui.horizontal(|ui| {
                        let mm = app.doc.master_audio.master_muted;
                        if ui
                            .add(egui::Button::new("🔇").fill(if mm {
                                theme::live_red()
                            } else {
                                Color32::from_rgb(56, 60, 70)
                            }))
                            .clicked()
                        {
                            app.doc.master_audio.master_muted = !mm;
                        }
                        let mon = app.doc.master_audio.master_monitor_on;
                        if ui
                            .add(egui::Button::new("🎧").fill(if mon {
                                theme::gold()
                            } else {
                                Color32::from_rgb(56, 60, 70)
                            }))
                            .clicked()
                        {
                            app.doc.master_audio.master_monitor_on = !mon;
                        }
                    });
                });
            });

            ui.separator();
            ui.label(RichText::new("Monitor Device:").size(10.0).color(theme::text_muted()));
            egui::ComboBox::from_id_salt("pro_master_dev")
                .width(216.0)
                .selected_text(&app.doc.master_audio.playback_device)
                .show_ui(ui, |ui| {
                    for dev in audio_outputs {
                        ui.selectable_value(
                            &mut app.doc.master_audio.playback_device,
                            dev.id.clone(),
                            &dev.name,
                        );
                    }
                });
            ui.checkbox(
                &mut app.doc.master_audio.feedback_detection,
                "Feedback Protection",
            );
        });
}

/// Shared parameter editor for all 16 native Rust audio effects
pub fn draw_audio_fx_params(ui: &mut Ui, kind: &mut AudioEffectKind) {
    ui.indent("fx_params", |ui| {
        ui.spacing_mut().slider_width = 92.0;
        match kind {
            AudioEffectKind::Eq { low_gain_db, mid_gain_db, high_gain_db } => {
                ui.add(egui::Slider::new(low_gain_db, -15.0..=15.0).text("Low"));
                ui.add(egui::Slider::new(mid_gain_db, -15.0..=15.0).text("Mid"));
                ui.add(egui::Slider::new(high_gain_db, -15.0..=15.0).text("High"));
            }
            AudioEffectKind::Dynamics { threshold_db, ratio, makeup_db, .. } => {
                ui.add(egui::Slider::new(threshold_db, -48.0..=0.0).text("Thresh"));
                ui.add(egui::Slider::new(ratio, 1.0..=16.0).text("Ratio"));
                ui.add(egui::Slider::new(makeup_db, 0.0..=18.0).text("Gain"));
            }
            AudioEffectKind::Limiter { ceiling_db, .. } => {
                ui.add(egui::Slider::new(ceiling_db, -12.0..=0.0).text("Ceil"));
            }
            AudioEffectKind::Loudness { target_lufs } => {
                ui.add(egui::Slider::new(target_lufs, -24.0..=-6.0).text("LUFS"));
            }
            AudioEffectKind::MultiBand { low_thresh_db, mid_thresh_db, high_thresh_db } => {
                ui.add(egui::Slider::new(low_thresh_db, -40.0..=0.0).text("Lo"));
                ui.add(egui::Slider::new(mid_thresh_db, -40.0..=0.0).text("Mid"));
                ui.add(egui::Slider::new(high_thresh_db, -40.0..=0.0).text("Hi"));
            }
            AudioEffectKind::DeEss { threshold_db, reduction_db, .. } => {
                ui.add(egui::Slider::new(threshold_db, -40.0..=0.0).text("Thresh"));
                ui.add(egui::Slider::new(reduction_db, 0.0..=18.0).text("Red"));
            }
            AudioEffectKind::NoiseReduction { gate_threshold_db, attenuation_db } => {
                ui.add(egui::Slider::new(gate_threshold_db, -60.0..=-10.0).text("Gate"));
                ui.add(egui::Slider::new(attenuation_db, 0.0..=48.0).text("Atten"));
            }
            AudioEffectKind::Delay { delay_ms, feedback, mix }
            | AudioEffectKind::DubDelay { delay_ms, feedback, mix, .. } => {
                ui.add(egui::Slider::new(delay_ms, 10.0..=1200.0).text("ms"));
                ui.add(egui::Slider::new(feedback, 0.0..=0.9).text("FB"));
                ui.add(egui::Slider::new(mix, 0.0..=1.0).text("Mix"));
            }
            AudioEffectKind::Reverb { room_size, damping, mix } => {
                ui.add(egui::Slider::new(room_size, 0.0..=1.0).text("Room"));
                ui.add(egui::Slider::new(damping, 0.0..=0.95).text("Damp"));
                ui.add(egui::Slider::new(mix, 0.0..=1.0).text("Mix"));
            }
            AudioEffectKind::Chorus { rate_hz, depth_ms, mix } => {
                ui.add(egui::Slider::new(rate_hz, 0.1..=5.0).text("Rate"));
                ui.add(egui::Slider::new(depth_ms, 0.5..=12.0).text("Depth"));
                ui.add(egui::Slider::new(mix, 0.0..=1.0).text("Mix"));
            }
            AudioEffectKind::Flanger { rate_hz, depth_ms, feedback, mix } => {
                ui.add(egui::Slider::new(rate_hz, 0.05..=4.0).text("Rate"));
                ui.add(egui::Slider::new(depth_ms, 0.2..=6.0).text("Depth"));
                ui.add(egui::Slider::new(feedback, -0.85..=0.85).text("FB"));
                ui.add(egui::Slider::new(mix, 0.0..=1.0).text("Mix"));
            }
            AudioEffectKind::Phaser { rate_hz, depth, feedback, mix } => {
                ui.add(egui::Slider::new(rate_hz, 0.05..=5.0).text("Rate"));
                ui.add(egui::Slider::new(depth, 0.0..=1.0).text("Depth"));
                ui.add(egui::Slider::new(feedback, 0.0..=0.85).text("FB"));
                ui.add(egui::Slider::new(mix, 0.0..=1.0).text("Mix"));
            }
            AudioEffectKind::Saturation { drive, mix } => {
                ui.add(egui::Slider::new(drive, 1.0..=12.0).text("Drive"));
                ui.add(egui::Slider::new(mix, 0.0..=1.0).text("Mix"));
            }
            AudioEffectKind::StereoWidener { width } => {
                ui.add(egui::Slider::new(width, 0.0..=2.5).text("Width"));
            }
            AudioEffectKind::Exciter { drive, freq_hz, mix } => {
                ui.add(egui::Slider::new(drive, 1.0..=8.0).text("Drive"));
                ui.add(egui::Slider::new(freq_hz, 1500.0..=10000.0).text("Hz"));
                ui.add(egui::Slider::new(mix, 0.0..=1.0).text("Mix"));
            }
        }
    });
}
