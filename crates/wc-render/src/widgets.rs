use ab_glyph::{Font, FontArc, PxScale, ScaleFont};
use chrono::Local;
use parking_lot::RwLock;
use std::collections::HashMap;
use std::sync::OnceLock;
use wc_core::{
    BroadcastGraphicConfig, BroadcastGraphicKind, ClockMode, ClockWidgetConfig,
    CommentOverlayConfig, EmergencySlateConfig, NewsTickerConfig, ScoreboardConfig,
    SolidColorConfig, SolidFillKind, SportKind, TextJustify, TextSourceMode, TextVAlign,
    TextWidgetConfig,
};

static SYSTEM_FONT: OnceLock<Option<FontArc>> = OnceLock::new();

fn load_font() -> Option<&'static FontArc> {
    SYSTEM_FONT
        .get_or_init(|| {
            let candidates = [
                // Linux
                "/usr/share/fonts/google-carlito-fonts/Carlito-Bold.ttf",
                "/usr/share/fonts/google-droid-sans-fonts/DroidSans-Bold.ttf",
                "/usr/share/fonts/adwaita-sans-fonts/AdwaitaSans-Regular.ttf",
                "/usr/share/fonts/dejavu-sans-fonts/DejaVuSans-Bold.ttf",
                "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
                // macOS
                "/System/Library/Fonts/Supplemental/Arial Bold.ttf",
                "/System/Library/Fonts/Supplemental/Tahoma Bold.ttf",
                "/System/Library/Fonts/SFNS.ttf",
                "/Library/Fonts/Arial.ttf",
                // Windows
                "C:\\Windows\\Fonts\\tahomabd.ttf",
                "C:\\Windows\\Fonts\\segoeuib.ttf",
                "C:\\Windows\\Fonts\\arialbd.ttf",
            ];
            for p in candidates {
                if let Ok(bytes) = std::fs::read(p) {
                    if let Ok(font) = FontArc::try_from_vec(bytes) {
                        return Some(font);
                    }
                }
            }
            None
        })
        .as_ref()
}

pub fn render_solid_color(w: u32, h: u32, cfg: &SolidColorConfig, time_secs: f64) -> Vec<u8> {
    let mut buf = vec![0u8; (w * h * 4) as usize];
    if w == 0 || h == 0 {
        return buf;
    }
    if matches!(cfg.kind, SolidFillKind::Solid) {
        let c1 = cfg.color1;
        for px in buf.chunks_exact_mut(4) {
            px.copy_from_slice(&c1);
        }
        return buf;
    }
    let rad = cfg.angle_deg.to_radians();
    let dx = rad.cos();
    let dy = rad.sin();
    let c1 = cfg.color1;
    let c2 = cfg.color2;
    let acc = cfg.accent_color;
    let t_anim = (time_secs as f32) * cfg.motion_speed.clamp(0.0, 5.0);
    let wf = w as f32;
    let hf = h as f32;

    for y in 0..h {
        let vf = y as f32 / hf;
        for x in 0..w {
            let uf = x as f32 / wf;
            let (mut r, mut g, mut b, a) = match cfg.kind {
                SolidFillKind::Solid => (c1[0] as f32, c1[1] as f32, c1[2] as f32, c1[3] as f32),
                SolidFillKind::LinearGradient => {
                    let t = ((uf - 0.5) * dx + (vf - 0.5) * dy + 0.5).clamp(0.0, 1.0);
                    let inv = 1.0 - t;
                    (
                        c1[0] as f32 * inv + c2[0] as f32 * t,
                        c1[1] as f32 * inv + c2[1] as f32 * t,
                        c1[2] as f32 * inv + c2[2] as f32 * t,
                        c1[3] as f32 * inv + c2[3] as f32 * t,
                    )
                }
                SolidFillKind::RadialGradient => {
                    let rx = (uf - 0.5) * 2.0;
                    let ry = (vf - 0.5) * 2.0;
                    let t = (rx * rx + ry * ry).sqrt().clamp(0.0, 1.0);
                    let inv = 1.0 - t;
                    (
                        c1[0] as f32 * inv + c2[0] as f32 * t,
                        c1[1] as f32 * inv + c2[1] as f32 * t,
                        c1[2] as f32 * inv + c2[2] as f32 * t,
                        c1[3] as f32 * inv + c2[3] as f32 * t,
                    )
                }
                SolidFillKind::NewsGrid => {
                    // Breaking Newsroom animated dark gradient + scrolling perspective grid + accent sweep
                    let base = vf.clamp(0.0, 1.0);
                    let mut rr = c1[0] as f32 * (1.0 - base) + c2[0] as f32 * base;
                    let mut gg = c1[1] as f32 * (1.0 - base) + c2[1] as f32 * base;
                    let mut bb = c1[2] as f32 * (1.0 - base) + c2[2] as f32 * base;
                    let gx = ((uf * 18.0 + t_anim * 0.45).fract() - 0.5).abs();
                    let gy = ((vf * 10.0).fract() - 0.5).abs();
                    if gx < 0.025 || gy < 0.025 {
                        rr += acc[0] as f32 * 0.22;
                        gg += acc[1] as f32 * 0.22;
                        bb += acc[2] as f32 * 0.22;
                    }
                    let sweep = (1.0 - ((uf * 2.2 - vf * 0.6 - (t_anim * 0.35).fract() * 2.6).abs() * 3.5)).clamp(0.0, 1.0);
                    rr += acc[0] as f32 * sweep * 0.35;
                    gg += acc[1] as f32 * sweep * 0.35;
                    bb += acc[2] as f32 * sweep * 0.35;
                    (rr, gg, bb, 255.0)
                }
                SolidFillKind::WorldHorizon => {
                    // Curved broadcast globe horizon + rotating latitude/longitude shimmer
                    let cx = uf - 0.5;
                    let cy = vf - 1.08;
                    let dist = (cx * cx + cy * cy * 1.45).sqrt();
                    let glow = (1.0 - (dist - 0.68).abs() * 5.2).clamp(0.0, 1.0);
                    let shimmer = 0.5 + 0.5 * ((uf * 12.0 + t_anim * 0.8).sin() * (vf * 8.0).cos());
                    let t = vf.clamp(0.0, 1.0);
                    let rr = c1[0] as f32 * (1.0 - t) + c2[0] as f32 * t + acc[0] as f32 * glow * (0.55 + 0.35 * shimmer);
                    let gg = c1[1] as f32 * (1.0 - t) + c2[1] as f32 * t + acc[1] as f32 * glow * (0.55 + 0.35 * shimmer);
                    let bb = c1[2] as f32 * (1.0 - t) + c2[2] as f32 * t + acc[2] as f32 * glow * (0.55 + 0.35 * shimmer);
                    (rr, gg, bb, 255.0)
                }
                SolidFillKind::SportsArena => {
                    // Sweeping dual stadium floodlight beams over metallic arena gradient
                    let t = vf.clamp(0.0, 1.0);
                    let mut rr = c1[0] as f32 * (1.0 - t) + c2[0] as f32 * t;
                    let mut gg = c1[1] as f32 * (1.0 - t) + c2[1] as f32 * t;
                    let mut bb = c1[2] as f32 * (1.0 - t) + c2[2] as f32 * t;
                    let beam1_ang = (t_anim * 0.65).sin() * 0.35;
                    let beam2_ang = -(t_anim * 0.55 + 1.2).sin() * 0.35;
                    let b1 = (1.0 - ((uf - 0.18 - vf * (0.45 + beam1_ang)).abs() * 4.5)).clamp(0.0, 1.0) * (1.0 - vf * 0.45);
                    let b2 = (1.0 - ((uf - 0.82 + vf * (0.45 + beam2_ang)).abs() * 4.5)).clamp(0.0, 1.0) * (1.0 - vf * 0.45);
                    let beam = (b1 + b2).clamp(0.0, 1.0);
                    rr += acc[0] as f32 * beam * 0.55;
                    gg += acc[1] as f32 * beam * 0.55;
                    bb += acc[2] as f32 * beam * 0.55;
                    (rr, gg, bb, 255.0)
                }
                SolidFillKind::WorshipWaves => {
                    // Soft flowing ambient multi-sine light ribbons (ideal behind worship lyrics)
                    let w1 = (uf * 4.2 + t_anim * 0.55 + (vf * 3.1).sin()).sin() * 0.5 + 0.5;
                    let w2 = (uf * 2.5 - t_anim * 0.38 + vf * 4.0).cos() * 0.5 + 0.5;
                    let mix = (w1 * 0.55 + w2 * 0.45).clamp(0.0, 1.0);
                    let ridge = (1.0 - (vf - (0.5 + 0.18 * (uf * 5.0 + t_anim * 0.7).sin())).abs() * 5.0).clamp(0.0, 1.0);
                    let rr = c1[0] as f32 * (1.0 - mix) + c2[0] as f32 * mix + acc[0] as f32 * ridge * 0.38;
                    let gg = c1[1] as f32 * (1.0 - mix) + c2[1] as f32 * mix + acc[1] as f32 * ridge * 0.38;
                    let bb = c1[2] as f32 * (1.0 - mix) + c2[2] as f32 * mix + acc[2] as f32 * ridge * 0.38;
                    (rr, gg, bb, 255.0)
                }
                SolidFillKind::PodcastBokeh => {
                    // Warm dark studio backdrop with soft drifting bokeh light orbs
                    let t = ((uf - 0.5).powi(2) + (vf - 0.5).powi(2)).sqrt().clamp(0.0, 1.0);
                    let mut rr = c1[0] as f32 * (1.0 - t) + c2[0] as f32 * t;
                    let mut gg = c1[1] as f32 * (1.0 - t) + c2[1] as f32 * t;
                    let mut bb = c1[2] as f32 * (1.0 - t) + c2[2] as f32 * t;
                    let orbs: [(f32, f32, f32, f32); 5] = [
                        (0.18, 0.28, 0.14, 0.22),
                        (0.78, 0.24, 0.18, -0.18),
                        (0.52, 0.72, 0.20, 0.15),
                        (0.86, 0.76, 0.13, -0.25),
                        (0.26, 0.80, 0.16, 0.20),
                    ];
                    for (ox, oy, rad_o, spd) in orbs {
                        let px = (ox + (t_anim * spd).sin() * 0.06).clamp(0.0, 1.0);
                        let py = (oy + (t_anim * spd * 0.8).cos() * 0.05).clamp(0.0, 1.0);
                        let d = ((uf - px).powi(2) + ((vf - py) * 0.58).powi(2)).sqrt();
                        let glow = (1.0 - d / rad_o).clamp(0.0, 1.0).powi(2);
                        rr += acc[0] as f32 * glow * 0.42;
                        gg += acc[1] as f32 * glow * 0.42;
                        bb += acc[2] as f32 * glow * 0.42;
                    }
                    (rr, gg, bb, 255.0)
                }
                SolidFillKind::TechSlate => {
                    // Clean keynote/corporate slate with animated diagonal sheen bands
                    let t = ((uf + vf) * 0.5).clamp(0.0, 1.0);
                    let band = (((uf * 5.0 - vf * 3.0 - t_anim * 0.5).sin()) * 0.5 + 0.5).powi(4);
                    let rr = c1[0] as f32 * (1.0 - t) + c2[0] as f32 * t + acc[0] as f32 * band * 0.24;
                    let gg = c1[1] as f32 * (1.0 - t) + c2[1] as f32 * t + acc[1] as f32 * band * 0.24;
                    let bb = c1[2] as f32 * (1.0 - t) + c2[2] as f32 * t + acc[2] as f32 * band * 0.24;
                    (rr, gg, bb, 255.0)
                }
                SolidFillKind::VirtualStudioWall => {
                    // Architectural broadcast studio wall with vertical acoustic slats & horizontal LED accent bar
                    let slat = if ((uf * 28.0).fract()) < 0.08 { 0.78 } else { 1.0 };
                    let vig = (1.0 - ((uf - 0.5).abs() * 0.6 + (vf - 0.5).abs() * 0.5)).clamp(0.45, 1.0);
                    let mut rr = (c1[0] as f32 * (1.0 - vf) + c2[0] as f32 * vf) * slat * vig;
                    let mut gg = (c1[1] as f32 * (1.0 - vf) + c2[1] as f32 * vf) * slat * vig;
                    let mut bb = (c1[2] as f32 * (1.0 - vf) + c2[2] as f32 * vf) * slat * vig;
                    let led_glow = (1.0 - (vf - 0.72).abs() * 28.0).clamp(0.0, 1.0);
                    let pulse = 0.85 + 0.15 * (t_anim * 1.4).sin();
                    rr += acc[0] as f32 * led_glow * pulse;
                    gg += acc[1] as f32 * led_glow * pulse;
                    bb += acc[2] as f32 * led_glow * pulse;
                    (rr, gg, bb, 255.0)
                }
                SolidFillKind::BroadcastSafeGrid => {
                    // 90% Action Safe + 80% Title Safe + Rule-of-Thirds calibration plate
                    let mut rr = c1[0] as f32;
                    let mut gg = c1[1] as f32;
                    let mut bb = c1[2] as f32;
                    let on_action = (uf - 0.05).abs() < 0.003 || (uf - 0.95).abs() < 0.003 || (vf - 0.05).abs() < 0.004 || (vf - 0.95).abs() < 0.004;
                    let on_title = (uf - 0.10).abs() < 0.003 || (uf - 0.90).abs() < 0.003 || (vf - 0.10).abs() < 0.004 || (vf - 0.90).abs() < 0.004;
                    let on_center = (uf - 0.5).abs() < 0.002 || (vf - 0.5).abs() < 0.003;
                    if on_title {
                        rr = acc[0] as f32;
                        gg = acc[1] as f32;
                        bb = acc[2] as f32;
                    } else if on_action || on_center {
                        rr = 200.0;
                        gg = 210.0;
                        bb = 228.0;
                    }
                    (rr, gg, bb, 255.0)
                }
            };
            r = r.clamp(0.0, 255.0);
            g = g.clamp(0.0, 255.0);
            b = b.clamp(0.0, 255.0);
            let i = ((y * w + x) * 4) as usize;
            buf[i] = r as u8;
            buf[i + 1] = g as u8;
            buf[i + 2] = b as u8;
            buf[i + 3] = a.clamp(0.0, 255.0) as u8;
        }
    }
    buf
}

pub fn render_smpte_bars(w: u32, h: u32, time_secs: f64, label: &str) -> Vec<u8> {
    let mut buf = vec![0u8; (w * h * 4) as usize];
    let bars: [[u8; 3]; 7] = [
        [192, 192, 192],
        [192, 192, 0],
        [0, 192, 192],
        [0, 192, 0],
        [192, 0, 192],
        [192, 0, 0],
        [0, 0, 192],
    ];
    let sweep_x = (((time_secs * 180.0) as u32) % w.max(1)) as i32;

    for y in 0..h {
        for x in 0..w {
            let idx = ((y * w + x) * 4) as usize;
            let rgb = if y < (h * 3) / 4 {
                let bi = ((x * 7) / w.max(1)).min(6) as usize;
                bars[bi]
            } else {
                let l = ((x * 255) / w.max(1)) as u8;
                [l / 3, l / 3, l / 2]
            };
            buf[idx] = rgb[0];
            buf[idx + 1] = rgb[1];
            buf[idx + 2] = rgb[2];
            buf[idx + 3] = 255;
        }
    }
    // Moving broadcast motion sweep indicator
    let scale = (w as f32 / 1280.0).max(0.12);
    let sweep_w = (6.0 * scale).round().max(2.0) as i32;
    fill_rect(
        &mut buf,
        w,
        h,
        sweep_x - sweep_w / 2,
        (h * 3 / 4) as i32,
        sweep_w,
        (h / 4).max(1) as i32,
        [223, 155, 8, 255],
    );
    // Center label pill scaled proportionally so small thumbnails (e.g. 160x90) render cleanly
    let max_box_w = (w.saturating_sub(8) as i32).max(16);
    let box_w = ((560.0 * scale).round() as i32).clamp(16.min(max_box_w), max_box_w);
    let max_box_h = (h.saturating_sub(8) as i32).max(12);
    let box_h = ((68.0 * scale).round() as i32).clamp(12.min(max_box_h), max_box_h);
    let accent_w = (6.0 * scale).round().max(2.0) as i32;
    let bx = (w as i32 - box_w) / 2;
    let by = (h as i32 - box_h) / 2;
    fill_rect(&mut buf, w, h, bx, by, box_w, box_h, [20, 23, 30, 225]);
    fill_rect(&mut buf, w, h, bx, by, accent_w, box_h, [223, 155, 8, 255]);
    let ts = Local::now().format("%H:%M:%S").to_string();
    let fsize = (26.0 * scale).clamp(7.0, 48.0);
    let text_x = bx as f32 + (20.0 * scale).max(accent_w as f32 + 3.0);
    let text_y = by as f32 + box_h as f32 * 0.68;
    draw_text(&mut buf, w, h, &format!("{label}  |  {ts}"), text_x, text_y, fsize, [255, 255, 255, 255]);
    buf
}

pub fn render_text_widget(w: u32, h: u32, cfg: &TextWidgetConfig, time_secs: f64) -> Vec<u8> {
    let mut buf = vec![0u8; (w * h * 4) as usize];
    let display_text = match cfg.mode {
        TextSourceMode::Text => cfg.text.clone(),
        TextSourceMode::File => {
            if !cfg.file_path.is_empty() {
                std::fs::read_to_string(&cfg.file_path)
                    .map(|s| s.trim().to_string())
                    .unwrap_or_else(|_| cfg.text.clone())
            } else {
                cfg.text.clone()
            }
        }
        TextSourceMode::Rss => {
            if cfg.text.is_empty() {
                format!("RSS: {}", cfg.rss_url)
            } else {
                cfg.text.clone()
            }
        }
    };

    let scale_factor = (w as f32 / 1280.0).max(0.12);
    let main_size = (cfg.font_size * scale_factor).clamp(7.0, 160.0);
    let sub_size = (main_size * 0.56).clamp(6.0, 96.0);
    let sh_off = (2.0 * scale_factor).max(1.0);

    if cfg.lower_third_style {
        let pad_single = 18.0 * scale_factor;
        let pad_sub = 20.0 * scale_factor;
        let raw_bar_h = (main_size * 1.35
            + if cfg.subtitle.is_empty() {
                pad_single
            } else {
                sub_size * 1.4 + pad_sub
            }) as i32;
        let max_bar_h = ((h / 2) as i32).max(12);
        let min_bar_h = ((56.0 * scale_factor) as i32).clamp(10, max_bar_h);
        let bar_h = raw_bar_h.clamp(min_bar_h, max_bar_h);
        let margin_x = (w as f32 * 0.05) as i32;
        let bar_w = (w as i32 - margin_x * 2).max(16);
        let accent_w = (8.0 * scale_factor).round().max(2.0) as i32;
        let text_pad = (24.0 * scale_factor).round().max(accent_w as f32 + 3.0) as i32;
        let bar_y = match cfg.valign {
            TextVAlign::Top => (h as f32 * 0.06) as i32,
            TextVAlign::Center => (h as i32 - bar_h) / 2,
            TextVAlign::Bottom => h as i32 - bar_h - (h as f32 * 0.08) as i32,
        };
        if cfg.bg_enabled {
            fill_rect(&mut buf, w, h, margin_x, bar_y, bar_w, bar_h, cfg.bg_color);
            fill_rect(&mut buf, w, h, margin_x, bar_y, accent_w, bar_h, cfg.accent_bar_color);
        }
        let mut logo_shift = 0_i32;
        if !cfg.logo_path.is_empty() {
            let lpad = (6.0 * scale_factor).round().max(2.0) as i32;
            let lsz = (bar_h - lpad * 2).max(10);
            if blit_logo_from_path(&mut buf, w, h, margin_x + accent_w + lpad, bar_y + lpad, lsz, lsz, &cfg.logo_path) {
                logo_shift = lsz + lpad * 2;
            }
        }
        let crawl_off = if cfg.crawl_speed_px_per_sec.abs() > 0.1 {
            -((time_secs as f32 * cfg.crawl_speed_px_per_sec * scale_factor)
                % (w as f32 + 400.0 * scale_factor))
                + w as f32
        } else {
            0.0
        };
        let tx = match cfg.justify {
            TextJustify::Left => (margin_x + text_pad + logo_shift) as f32 + crawl_off,
            TextJustify::Center => (w as f32 * 0.5 - measure_text(&display_text, main_size) * 0.5) + crawl_off,
            TextJustify::Right => (margin_x + bar_w - text_pad) as f32 - measure_text(&display_text, main_size) + crawl_off,
        };
        let ty = bar_y as f32 + main_size * 1.05 + 8.0 * scale_factor;
        if cfg.shadow_enabled {
            draw_text(&mut buf, w, h, &display_text, tx + sh_off, ty + sh_off, main_size, [0, 0, 0, 180]);
        }
        draw_text(&mut buf, w, h, &display_text, tx, ty, main_size, cfg.text_color);

        if !cfg.subtitle.is_empty() {
            let sy = ty + sub_size * 1.2 + 4.0 * scale_factor;
            draw_text(&mut buf, w, h, &cfg.subtitle, tx, sy, sub_size, [210, 214, 224, 240]);
        }
    } else {
        let tw = measure_text(&display_text, main_size);
        let tx = match cfg.justify {
            TextJustify::Left => w as f32 * 0.06,
            TextJustify::Center => (w as f32 - tw) * 0.5,
            TextJustify::Right => w as f32 * 0.94 - tw,
        };
        let ty = match cfg.valign {
            TextVAlign::Top => h as f32 * 0.15,
            TextVAlign::Center => h as f32 * 0.52,
            TextVAlign::Bottom => h as f32 * 0.88,
        };
        if cfg.bg_enabled {
            let pad = 16.0 * scale_factor;
            fill_rect(
                &mut buf,
                w,
                h,
                (tx - pad) as i32,
                (ty - main_size) as i32,
                (tw + pad * 2.0) as i32,
                (main_size * 1.35) as i32,
                cfg.bg_color,
            );
        }
        if cfg.shadow_enabled {
            draw_text(&mut buf, w, h, &display_text, tx + sh_off, ty + sh_off, main_size, [0, 0, 0, 190]);
        }
        draw_text(&mut buf, w, h, &display_text, tx, ty, main_size, cfg.text_color);
    }

    buf
}

pub fn render_clock_widget(w: u32, h: u32, cfg: &ClockWidgetConfig) -> Vec<u8> {
    let mut buf = vec![0u8; (w * h * 4) as usize];
    let text = match cfg.mode {
        ClockMode::WallClock => {
            if cfg.show_date {
                Local::now().format("%Y-%m-%d  %H:%M:%S").to_string()
            } else {
                Local::now().format("%H:%M:%S").to_string()
            }
        }
        ClockMode::Countdown => {
            let rem = cfg.countdown_start_secs - cfg.elapsed_secs;
            let val = if cfg.stop_at_zero { rem.max(0.0) } else { rem };
            format_hms(val)
        }
        ClockMode::Stopwatch => format_hms(cfg.elapsed_secs),
    };

    let scale = (w as f32 / 1280.0).max(0.12);
    let fsize = (cfg.font_size * scale).clamp(8.0, 140.0);
    let tw = measure_text(&text, fsize);
    let pad_x = 26.0 * scale;
    let pad_y = 14.0 * scale;
    let bx = (w as f32 - tw - pad_x * 2.0 - 28.0 * scale).max(4.0 * scale) as i32;
    let by = (24.0 * scale) as i32;
    let bw = (tw + pad_x * 2.0).max(8.0) as i32;
    let bh = (fsize * 1.25 + pad_y * 2.0).max(8.0) as i32;
    let accent_h = (4.0 * scale).round().max(1.0) as i32;

    fill_rect(&mut buf, w, h, bx, by, bw, bh, cfg.bg_color);
    fill_rect(&mut buf, w, h, bx, by, bw, accent_h, [223, 155, 8, 255]);
    draw_text(&mut buf, w, h, &text, bx as f32 + pad_x, by as f32 + pad_y + fsize * 0.92, fsize, cfg.text_color);
    buf
}

pub fn render_scoreboard_widget(w: u32, h: u32, cfg: &ScoreboardConfig) -> Vec<u8> {
    let mut buf = vec![0u8; (w * h * 4) as usize];
    let scale = (w as f32 / 1280.0).max(0.12);

    // Pro Broadcast Sports Bug (Football, Netball, Basketball, Volleyball, Rugby, Esports)
    let bx = (28.0 * scale).round() as i32;
    let by = (20.0 * scale).round() as i32;
    let header_h = (26.0 * scale).round().max(8.0) as i32;
    let main_h = (56.0 * scale).round().max(14.0) as i32;
    let bw = (640.0 * scale).round().max(72.0) as i32;
    let strip_w = (8.0 * scale).round().max(2.0) as i32;

    // 1. Top League & LIVE Pill Header
    fill_rect(&mut buf, w, h, bx, by, bw, header_h, [14, 17, 24, 245]);
    let live_w = (54.0 * scale).round().max(14.0) as i32;
    fill_rect(&mut buf, w, h, bx, by, live_w, header_h, [214, 34, 22, 255]);
    let hdr_f = (14.0 * scale).clamp(5.0, 24.0);
    let hdr_ty = by as f32 + header_h as f32 * 0.72;
    draw_text(&mut buf, w, h, "LIVE", bx as f32 + (10.0 * scale).max(2.0), hdr_ty, hdr_f, [255, 255, 255, 255]);
    let league = if cfg.league_title.is_empty() {
        cfg.sport.label().to_uppercase()
    } else {
        cfg.league_title.clone()
    };
    draw_text(&mut buf, w, h, &league, (bx + live_w) as f32 + (12.0 * scale).max(2.0), hdr_ty, hdr_f, [232, 235, 242, 255]);
    if !cfg.sponsor_text.is_empty() {
        let sp_f = (12.0 * scale).clamp(5.0, 20.0);
        let sp_w = measure_text(&cfg.sponsor_text, sp_f);
        draw_text(
            &mut buf,
            w,
            h,
            &cfg.sponsor_text,
            (bx + bw) as f32 - sp_w - (10.0 * scale).max(2.0),
            hdr_ty,
            sp_f,
            [223, 155, 8, 255],
        );
    }

    // 2. Main Score Row: [Home Color | Home Name | Home Score | Clock + Period | Away Score | Away Name | Away Color]
    let my = by + header_h;
    fill_rect(&mut buf, w, h, bx, my, bw, main_h, cfg.bg_color);

    let team_w = (190.0 * scale).round().max(18.0) as i32;
    let score_w = (58.0 * scale).round().max(12.0) as i32;
    let clock_w = (bw - 2 * (team_w + score_w)).max((48.0 * scale).round().max(16.0) as i32);

    // Home block
    fill_rect(&mut buf, w, h, bx, my, strip_w, main_h, cfg.home_color);
    let hs_x = bx + team_w;
    fill_rect(&mut buf, w, h, hs_x, my, score_w, main_h, cfg.home_color);

    // Center Clock & Period block
    let clk_x = hs_x + score_w;
    fill_rect(&mut buf, w, h, clk_x, my, clock_w, main_h, [28, 32, 42, 250]);

    // Away block
    let as_x = clk_x + clock_w;
    fill_rect(&mut buf, w, h, as_x, my, score_w, main_h, cfg.visitor_color);
    let av_x = as_x + score_w;
    fill_rect(&mut buf, w, h, bx + bw - strip_w, my, strip_w, main_h, cfg.visitor_color);

    let name_f = (23.0 * scale).clamp(6.0, 42.0);
    let score_f = (30.0 * scale).clamp(7.0, 52.0);
    let ty = my as f32 + main_h as f32 * 0.68;
    let home_lbl = if !cfg.home_abbr.is_empty() && bw < 320 {
        &cfg.home_abbr
    } else {
        &cfg.home_name
    };
    let away_lbl = if !cfg.visitor_abbr.is_empty() && bw < 320 {
        &cfg.visitor_abbr
    } else {
        &cfg.visitor_name
    };
    let logo_sz = (main_h - (10.0 * scale).round().max(2.0) as i32).max(10);
    let logo_pad = (5.0 * scale).round().max(1.0) as i32;
    let mut home_logo_off = 0_i32;
    if !cfg.home_logo_path.is_empty()
        && blit_logo_from_path(&mut buf, w, h, bx + strip_w + logo_pad, my + logo_pad, logo_sz, logo_sz, &cfg.home_logo_path)
    {
        home_logo_off = logo_sz + logo_pad;
    }
    let mut away_logo_off = 0_i32;
    if !cfg.visitor_logo_path.is_empty()
        && blit_logo_from_path(&mut buf, w, h, av_x + logo_pad, my + logo_pad, logo_sz, logo_sz, &cfg.visitor_logo_path)
    {
        away_logo_off = logo_sz + logo_pad;
    }
    draw_text(&mut buf, w, h, home_lbl, (bx + strip_w + home_logo_off) as f32 + (10.0 * scale).max(2.0), ty, name_f, cfg.text_color);
    draw_text(&mut buf, w, h, &cfg.home_score.to_string(), hs_x as f32 + (14.0 * scale).max(2.0), ty, score_f, [255, 255, 255, 255]);
    draw_text(&mut buf, w, h, &cfg.visitor_score.to_string(), as_x as f32 + (14.0 * scale).max(2.0), ty, score_f, [255, 255, 255, 255]);
    draw_text(&mut buf, w, h, away_lbl, (av_x + away_logo_off) as f32 + (10.0 * scale).max(2.0), ty, name_f, cfg.text_color);

    // Match clock & period in center column
    let total_s = cfg.clock_secs.max(0.0) as u64;
    let mins = total_s / 60;
    let secs = total_s % 60;
    let clk_str = if cfg.stoppage_mins > 0 {
        format!("{mins:02}:{secs:02} +{}", cfg.stoppage_mins)
    } else {
        format!("{mins:02}:{secs:02}")
    };
    let clk_f = (20.0 * scale).clamp(6.0, 34.0);
    let per_f = (12.5 * scale).clamp(5.0, 20.0);
    let clk_tw = measure_text(&clk_str, clk_f);
    let per_tw = measure_text(&cfg.period_label, per_f);
    draw_text(
        &mut buf,
        w,
        h,
        &clk_str,
        clk_x as f32 + (clock_w as f32 - clk_tw) * 0.5,
        my as f32 + main_h as f32 * 0.48,
        clk_f,
        [255, 255, 255, 255],
    );
    draw_text(
        &mut buf,
        w,
        h,
        &cfg.period_label,
        clk_x as f32 + (clock_w as f32 - per_tw) * 0.5,
        my as f32 + main_h as f32 * 0.84,
        per_f,
        [223, 155, 8, 255],
    );

    // Netball Centre Pass indicator (`C` badge) or Football Yellow/Red card pips
    let pip_w = (7.0 * scale).round().max(2.0) as i32;
    let pip_h = (10.0 * scale).round().max(3.0) as i32;
    let pip_y = my + (4.0 * scale).round() as i32;
    if cfg.sport == SportKind::Netball {
        let cp_x = if cfg.centre_pass_home {
            hs_x - (22.0 * scale).round().max(8.0) as i32
        } else {
            bx + bw - strip_w - (22.0 * scale).round().max(8.0) as i32
        };
        let cp_sz = (18.0 * scale).round().max(7.0) as i32;
        fill_rect(&mut buf, w, h, cp_x, pip_y, cp_sz, cp_sz, [223, 155, 8, 255]);
        draw_text(&mut buf, w, h, "C", cp_x as f32 + (4.0 * scale).max(1.0), pip_y as f32 + cp_sz as f32 * 0.8, (12.0 * scale).clamp(5.0, 20.0), [18, 20, 26, 255]);
    } else {
        // Home yellow/red card indicators
        let mut cx = hs_x - pip_w - (4.0 * scale).round() as i32;
        for _ in 0..cfg.home_red_cards.min(3) {
            fill_rect(&mut buf, w, h, cx, pip_y, pip_w, pip_h, [224, 34, 24, 255]);
            cx -= pip_w + 2;
        }
        for _ in 0..cfg.home_yellow_cards.min(4) {
            fill_rect(&mut buf, w, h, cx, pip_y, pip_w, pip_h, [245, 206, 24, 255]);
            cx -= pip_w + 2;
        }
        // Away yellow/red card indicators
        let mut ax = bx + bw - strip_w - pip_w - (4.0 * scale).round() as i32;
        for _ in 0..cfg.visitor_red_cards.min(3) {
            fill_rect(&mut buf, w, h, ax, pip_y, pip_w, pip_h, [224, 34, 24, 255]);
            ax -= pip_w + 2;
        }
        for _ in 0..cfg.visitor_yellow_cards.min(4) {
            fill_rect(&mut buf, w, h, ax, pip_y, pip_w, pip_h, [245, 206, 24, 255]);
            ax -= pip_w + 2;
        }
    }

    // 3. Animated Live Event Toast Banner (GOAL! / YELLOW CARD / RED CARD / SUBSTITUTION)
    if cfg.event_banner_remaining_secs > 0.0 && !cfg.event_banner_text.is_empty() {
        let ev_y = my + main_h + (3.0 * scale).round().max(1.0) as i32;
        let ev_h = (32.0 * scale).round().max(10.0) as i32;
        let pulse = ((cfg.event_banner_remaining_secs * 6.0).sin() * 0.5 + 0.5).clamp(0.0, 1.0);
        let alpha = (210.0 + pulse * 45.0) as u8;
        let mut col = cfg.event_banner_color;
        col[3] = alpha;
        fill_rect(&mut buf, w, h, bx, ev_y, bw, ev_h, col);
        let ev_f = (18.0 * scale).clamp(6.0, 32.0);
        let ev_tw = measure_text(&cfg.event_banner_text, ev_f);
        draw_text(
            &mut buf,
            w,
            h,
            &cfg.event_banner_text,
            bx as f32 + (bw as f32 - ev_tw) * 0.5,
            ev_y as f32 + ev_h as f32 * 0.72,
            ev_f,
            [18, 20, 26, 255],
        );
    }

    buf
}

/// Broadcast horizontal scrolling News / Sports / Announcement Ticker Bar
pub fn render_ticker_widget(w: u32, h: u32, cfg: &NewsTickerConfig, time_secs: f64) -> Vec<u8> {
    let mut buf = vec![0u8; (w * h * 4) as usize];
    let scale = (w as f32 / 1280.0).max(0.12);
    let bar_h = (48.0 * scale).round().max(12.0) as i32;
    let bar_y = (h as i32 - bar_h - (16.0 * scale).round() as i32).max(0);
    let badge_w = (156.0 * scale).round().max(26.0) as i32;

    fill_rect(&mut buf, w, h, 0, bar_y, w as i32, bar_h, cfg.bg_color);
    fill_rect(&mut buf, w, h, 0, bar_y, w as i32, (3.0 * scale).round().max(1.0) as i32, cfg.badge_color);

    let full_text = if cfg.items.is_empty() {
        "LIVE BROADCAST COVERAGE".to_string()
    } else {
        cfg.items.join("   •   ")
    };
    let fsize = (cfg.font_size * scale).clamp(6.0, 42.0);
    let tw = measure_text(&full_text, fsize).max(120.0 * scale);
    let span = tw + (w as f32 - badge_w as f32).max(60.0);
    let offset = if cfg.running {
        (time_secs as f32 * cfg.scroll_speed_px * scale) % span
    } else {
        0.0
    };
    let tx = w as f32 - offset;
    let ty = bar_y as f32 + bar_h as f32 * 0.70;
    draw_text(&mut buf, w, h, &full_text, tx, ty, fsize, cfg.text_color);

    // Paint left badge over scrolled text so text clips cleanly behind the badge!
    fill_rect(&mut buf, w, h, 0, bar_y, badge_w, bar_h, cfg.badge_color);
    let bf = (18.0 * scale).clamp(6.0, 30.0);
    let bw_txt = measure_text(&cfg.badge_label, bf);
    draw_text(
        &mut buf,
        w,
        h,
        &cfg.badge_label,
        (badge_w as f32 - bw_txt) * 0.5,
        bar_y as f32 + bar_h as f32 * 0.70,
        bf,
        [255, 255, 255, 255],
    );

    buf
}

/// Broadcast On-Screen Audience Viewer Comment Lower-Third Overlay (YouTube Live / Facebook Live)
pub fn render_comment_overlay_widget(w: u32, h: u32, cfg: &CommentOverlayConfig) -> Vec<u8> {
    let mut buf = vec![0u8; (w * h * 4) as usize];
    let scale = (w as f32 / 1280.0).max(0.12);
    let bx = (48.0 * scale).round() as i32;
    let bw = (760.0 * scale).round().max(80.0).min(w as f32 - bx as f32 * 2.0) as i32;
    let bh = (118.0 * scale).round().max(26.0) as i32;
    let by = (h as i32 - bh - (42.0 * scale).round() as i32).max(4);
    let bar_w = (8.0 * scale).round().max(2.0) as i32;

    fill_rect(&mut buf, w, h, bx, by, bw, bh, cfg.bg_color);
    fill_rect(&mut buf, w, h, bx, by, bar_w, bh, cfg.accent_color);

    // Header row: Platform Pill + Author + Optional Pinned / Question badge
    let hdr_y = by + (10.0 * scale).round().max(2.0) as i32;
    let pill_h = (22.0 * scale).round().max(7.0) as i32;
    let pill_f = (13.0 * scale).clamp(5.0, 22.0);
    let plat_w = (measure_text(&cfg.platform, pill_f) + 18.0 * scale).round().max(20.0) as i32;
    let mut px = bx + bar_w + (14.0 * scale).round().max(3.0) as i32;
    fill_rect(&mut buf, w, h, px, hdr_y, plat_w, pill_h, cfg.accent_color);
    draw_text(&mut buf, w, h, &cfg.platform, px as f32 + (9.0 * scale).max(2.0), hdr_y as f32 + pill_h as f32 * 0.74, pill_f, [255, 255, 255, 255]);
    px += plat_w + (10.0 * scale).round().max(2.0) as i32;

    if cfg.is_question {
        let q_w = (82.0 * scale).round().max(18.0) as i32;
        fill_rect(&mut buf, w, h, px, hdr_y, q_w, pill_h, [223, 155, 8, 255]);
        draw_text(&mut buf, w, h, "QUESTION", px as f32 + (8.0 * scale).max(2.0), hdr_y as f32 + pill_h as f32 * 0.74, pill_f, [18, 20, 26, 255]);
        px += q_w + (10.0 * scale).round().max(2.0) as i32;
    } else if cfg.pinned {
        let p_w = (64.0 * scale).round().max(16.0) as i32;
        fill_rect(&mut buf, w, h, px, hdr_y, p_w, pill_h, [54, 60, 74, 255]);
        draw_text(&mut buf, w, h, "PINNED", px as f32 + (8.0 * scale).max(2.0), hdr_y as f32 + pill_h as f32 * 0.74, pill_f, [223, 155, 8, 255]);
        px += p_w + (10.0 * scale).round().max(2.0) as i32;
    }

    let auth_f = (18.0 * scale).clamp(6.0, 28.0);
    draw_text(&mut buf, w, h, &cfg.author, px as f32, hdr_y as f32 + pill_h as f32 * 0.80, auth_f, [228, 232, 240, 255]);

    // Quoted message text
    let msg_f = (25.0 * scale).clamp(7.0, 38.0);
    let quoted = format!("\"{}\"", cfg.message);
    draw_text(
        &mut buf,
        w,
        h,
        &quoted,
        (bx + bar_w) as f32 + (14.0 * scale).max(3.0),
        by as f32 + bh as f32 * 0.76,
        msg_f,
        [255, 255, 255, 255],
    );

    buf
}

/// Full-frame Emergency Fallback Slate rendered over Program when Emergency Slate is active
pub fn render_emergency_slate(w: u32, h: u32, cfg: &EmergencySlateConfig) -> Vec<u8> {
    let mut buf = vec![0u8; (w * h * 4) as usize];
    let scale = (w as f32 / 1280.0).max(0.12);
    fill_rect(&mut buf, w, h, 0, 0, w as i32, h as i32, cfg.bg_color);
    let bar_h = (6.0 * scale).round().max(2.0) as i32;
    fill_rect(&mut buf, w, h, 0, (h as f32 * 0.36) as i32, w as i32, bar_h, [223, 155, 8, 255]);
    fill_rect(&mut buf, w, h, 0, (h as f32 * 0.64) as i32, w as i32, bar_h, [223, 155, 8, 255]);

    let hf = (42.0 * scale).clamp(10.0, 64.0);
    let sf = (22.0 * scale).clamp(7.0, 32.0);
    let htw = measure_text(&cfg.headline, hf);
    let stw = measure_text(&cfg.subtext, sf);
    draw_text(&mut buf, w, h, &cfg.headline, (w as f32 - htw) * 0.5, h as f32 * 0.49, hf, [255, 255, 255, 255]);
    draw_text(&mut buf, w, h, &cfg.subtext, (w as f32 - stw) * 0.5, h as f32 * 0.58, sf, [200, 206, 220, 255]);
    buf
}

/// Render all 9 modular Broadcast Graphic Templates (Sports, News, Podcasts & Talk Shows)
/// onto an alpha-transparent RGBA canvas ready for live compositing over cameras.
pub fn render_broadcast_graphic_widget(
    w: u32,
    h: u32,
    cfg: &BroadcastGraphicConfig,
    time_secs: f64,
) -> Vec<u8> {
    let mut buf = vec![0u8; (w * h * 4) as usize];
    if w == 0 || h == 0 {
        return buf;
    }
    let s = (w as f32 / 1280.0).max(0.12);

    match cfg.kind {
        BroadcastGraphicKind::MatchupBanner => {
            let cw = (w as f32 * 0.78).round() as i32;
            let ch = (h as f32 * 0.44).round() as i32;
            let cx = (w as i32 - cw) / 2;
            let cy = (h as f32 * 0.28).round() as i32;
            let skew = (14.0 * s).round().max(3.0) as i32;
            fill_gradient_rect(&mut buf, w, h, cx, cy, cw, ch, [22, 28, 42, 242], cfg.bg_color);
            let hdr_h = (38.0 * s).round().max(10.0) as i32;
            fill_gradient_rect(&mut buf, w, h, cx, cy, cw, hdr_h, [42, 50, 68, 250], [22, 27, 40, 250]);
            fill_rect(&mut buf, w, h, cx, cy + hdr_h - (2.0 * s).max(1.0) as i32, cw, (2.0 * s).max(1.0) as i32, [223, 155, 8, 255]);
            let bf = (17.0 * s).clamp(6.0, 28.0);
            let bw = measure_text(&cfg.badge_text, bf);
            draw_text(&mut buf, w, h, &cfg.badge_text, cx as f32 + (cw as f32 - bw) * 0.5, cy as f32 + hdr_h as f32 * 0.72, bf, [242, 186, 48, 255]);

            let team_y = cy + hdr_h + (16.0 * s).round() as i32;
            let team_h = (64.0 * s).round().max(16.0) as i32;
            let half = cw / 2;
            let bar = (10.0 * s).round().max(3.0) as i32;
            // Slanted metallic team bars inspired by broadcast sports matchup cards
            fill_slanted_rect(&mut buf, w, h, cx + (16.0 * s) as i32, team_y, bar, team_h, skew / 2, cfg.accent_color);
            fill_slanted_rect(&mut buf, w, h, cx + cw - (16.0 * s) as i32 - bar, team_y, bar, team_h, -skew / 2, cfg.secondary_color);
            fill_slanted_rect(&mut buf, w, h, cx + half - (62.0 * s) as i32, team_y + (4.0 * s) as i32, (124.0 * s) as i32, team_h - (8.0 * s) as i32, skew / 2, [28, 34, 48, 245]);

            let tf = (30.0 * s).clamp(8.0, 44.0);
            let tlogo = (team_h - (8.0 * s) as i32).max(12);
            let mut h_off = 0_i32;
            if !cfg.primary_image_path.is_empty()
                && blit_logo_from_path(&mut buf, w, h, cx + (30.0 * s) as i32, team_y + (4.0 * s) as i32, tlogo, tlogo, &cfg.primary_image_path)
            {
                h_off = tlogo + (10.0 * s) as i32;
            }
            let mut a_off = 0_i32;
            if !cfg.secondary_image_path.is_empty()
                && blit_logo_from_path(&mut buf, w, h, cx + cw - (30.0 * s) as i32 - tlogo, team_y + (4.0 * s) as i32, tlogo, tlogo, &cfg.secondary_image_path)
            {
                a_off = tlogo + (10.0 * s) as i32;
            }
            draw_text(&mut buf, w, h, &cfg.title, (cx + (38.0 * s) as i32 + h_off) as f32, team_y as f32 + team_h as f32 * 0.68, tf, cfg.text_color);
            let sw = measure_text(&cfg.subtitle, tf * 1.15);
            draw_text(&mut buf, w, h, &cfg.subtitle, cx as f32 + half as f32 - sw * 0.5, team_y as f32 + team_h as f32 * 0.70, tf * 1.15, [242, 186, 48, 255]);
            let aw = measure_text(&cfg.secondary_text, tf);
            draw_text(&mut buf, w, h, &cfg.secondary_text, (cx + cw - (38.0 * s) as i32 - a_off) as f32 - aw, team_y as f32 + team_h as f32 * 0.68, tf, cfg.text_color);

            let mut sy = team_y + team_h + (18.0 * s).round() as i32;
            let row_h = (32.0 * s).round().max(9.0) as i32;
            let sf = (16.0 * s).clamp(5.5, 24.0);
            for (k, v) in cfg.stats.iter().take(4) {
                fill_gradient_rect(&mut buf, w, h, cx + (24.0 * s) as i32, sy, cw - (48.0 * s) as i32, row_h - 3, [34, 42, 58, 225], [24, 30, 44, 225]);
                draw_text(&mut buf, w, h, k, (cx + (36.0 * s) as i32) as f32, sy as f32 + row_h as f32 * 0.66, sf, [185, 194, 212, 255]);
                let vw = measure_text(v, sf);
                draw_text(&mut buf, w, h, v, (cx + cw - (36.0 * s) as i32) as f32 - vw, sy as f32 + row_h as f32 * 0.66, sf, cfg.text_color);
                sy += row_h;
            }
        }
        BroadcastGraphicKind::PlayerStatCard => {
            let cw = (w as f32 * 0.62).round() as i32;
            let ch = (118.0 * s).round().max(32.0) as i32;
            let cx = (48.0 * s).round() as i32;
            let cy = h as i32 - ch - (48.0 * s).round() as i32;
            fill_rect(&mut buf, w, h, cx, cy, cw, ch, cfg.bg_color);
            let jw = (92.0 * s).round().max(22.0) as i32;
            fill_rect(&mut buf, w, h, cx, cy, jw, ch, cfg.secondary_color);
            fill_rect(&mut buf, w, h, cx, cy, cw, (4.0 * s).round().max(2.0) as i32, cfg.accent_color);
            let jf = (44.0 * s).clamp(11.0, 62.0);
            let jtxt = format!("#{}", cfg.jersey_number);
            let jtw = measure_text(&jtxt, jf);
            draw_text(&mut buf, w, h, &jtxt, cx as f32 + (jw as f32 - jtw) * 0.5, cy as f32 + ch as f32 * 0.66, jf, [255, 255, 255, 255]);

            let mut photo_off = 0_i32;
            if !cfg.primary_image_path.is_empty() {
                let psz = (ch - (12.0 * s) as i32).max(16);
                if blit_logo_from_path(&mut buf, w, h, cx + jw + (8.0 * s) as i32, cy + (6.0 * s) as i32, psz, psz, &cfg.primary_image_path) {
                    photo_off = psz + (8.0 * s) as i32;
                }
            }
            let tx = cx + jw + photo_off + (18.0 * s).round() as i32;
            let nf = (26.0 * s).clamp(7.0, 38.0);
            let subf = (14.5 * s).clamp(5.0, 22.0);
            draw_text(&mut buf, w, h, &cfg.title, tx as f32, cy as f32 + ch as f32 * 0.36, nf, cfg.text_color);
            draw_text(&mut buf, w, h, &cfg.subtitle, tx as f32, cy as f32 + ch as f32 * 0.56, subf, cfg.accent_color);

            let mut mx = tx;
            let my = cy + (ch as f32 * 0.66) as i32;
            let mh = (ch as f32 * 0.28).max(8.0) as i32;
            let mf = (14.0 * s).clamp(5.0, 21.0);
            for (k, v) in cfg.stats.iter().take(4) {
                let lbl = format!("{k}: {v}");
                let pw = (measure_text(&lbl, mf) + 18.0 * s).round().max(26.0) as i32;
                fill_rect(&mut buf, w, h, mx, my, pw, mh, [34, 40, 56, 235]);
                draw_text(&mut buf, w, h, &lbl, mx as f32 + (9.0 * s), my as f32 + mh as f32 * 0.74, mf, [242, 245, 252, 255]);
                mx += pw + (8.0 * s).round() as i32;
            }
        }
        BroadcastGraphicKind::EventAlert => {
            let cw = (w as f32 * 0.58).round() as i32;
            let ch = (92.0 * s).round().max(26.0) as i32;
            let cx = (w as i32 - cw) / 2;
            let cy = h as i32 - ch - (64.0 * s).round() as i32;
            let skew = (16.0 * s).round().max(4.0) as i32;
            // Slanted broadcast alert bar (gold/green badge + dark metallic body)
            fill_slanted_rect(&mut buf, w, h, cx, cy, cw, ch, skew, cfg.bg_color);
            let badge_w = (182.0 * s).round().max(42.0) as i32;
            fill_slanted_rect(&mut buf, w, h, cx, cy, badge_w, ch, skew, cfg.accent_color);
            // Thin bright top highlight line
            fill_slanted_rect(&mut buf, w, h, cx, cy, cw, (3.0 * s).round().max(1.0) as i32, skew, cfg.secondary_color);
            let bf = (21.0 * s).clamp(6.5, 30.0);
            let bw = measure_text(&cfg.badge_text, bf);
            draw_text(&mut buf, w, h, &cfg.badge_text, cx as f32 + (badge_w as f32 - bw) * 0.5, cy as f32 + ch as f32 * 0.60, bf, [16, 18, 24, 255]);

            // Optional Player Coming IN photo (green frame) & Player Going OUT photo (red frame)
            let mut sub_img_off = 0_i32;
            let p_sz = (ch - (14.0 * s) as i32).max(16);
            if !cfg.primary_image_path.is_empty() {
                let px = cx + badge_w + (14.0 * s) as i32;
                let py = cy + (7.0 * s) as i32;
                fill_rect(&mut buf, w, h, px - 2, py - 2, p_sz + 4, p_sz + 4, [34, 196, 94, 255]);
                if blit_logo_from_path(&mut buf, w, h, px, py, p_sz, p_sz, &cfg.primary_image_path) {
                    sub_img_off += p_sz + (10.0 * s) as i32;
                }
            }
            if !cfg.secondary_image_path.is_empty() {
                let px = cx + badge_w + (14.0 * s) as i32 + sub_img_off;
                let py = cy + (7.0 * s) as i32;
                fill_rect(&mut buf, w, h, px - 2, py - 2, p_sz + 4, p_sz + 4, [218, 44, 40, 255]);
                if blit_logo_from_path(&mut buf, w, h, px, py, p_sz, p_sz, &cfg.secondary_image_path) {
                    sub_img_off += p_sz + (10.0 * s) as i32;
                }
            }
            let tx = (cx + badge_w + sub_img_off + (20.0 * s) as i32) as f32;
            let tf = (24.0 * s).clamp(7.0, 34.0);
            let sf = (18.0 * s).clamp(5.5, 26.0);
            draw_text(&mut buf, w, h, &cfg.title, tx, cy as f32 + ch as f32 * 0.42, tf, [120, 242, 152, 255]);
            draw_text(&mut buf, w, h, &cfg.subtitle, tx, cy as f32 + ch as f32 * 0.78, sf, [255, 130, 124, 255]);
            let mw = measure_text(&cfg.secondary_text, sf * 0.85);
            draw_text(&mut buf, w, h, &cfg.secondary_text, (cx + cw - (18.0 * s) as i32) as f32 - mw, cy as f32 + ch as f32 * 0.58, sf * 0.85, [202, 208, 224, 255]);
        }
        BroadcastGraphicKind::BreakingNewsLowerThird => {
            let cw = (w as f32 * 0.82).round() as i32;
            let ch = (108.0 * s).round().max(28.0) as i32;
            let cx = (52.0 * s).round() as i32;
            let cy = h as i32 - ch - (58.0 * s).round() as i32;
            let skew = (18.0 * s).round().max(4.0) as i32;
            let top_h = (30.0 * s).round().max(8.0) as i32;
            let top_f = (16.5 * s).clamp(5.5, 24.0);
            let top_w = (measure_text(&cfg.badge_text, top_f) + 36.0 * s).round().max(54.0) as i32;

            // Slanted futuristic Breaking News top badge (red/accent parallelogram)
            fill_slanted_rect(&mut buf, w, h, cx + skew / 2, cy - top_h, top_w, top_h, skew / 2, cfg.accent_color);
            draw_text(&mut buf, w, h, &cfg.badge_text, cx as f32 + skew as f32 * 0.5 + 14.0 * s, cy as f32 - top_h as f32 * 0.25, top_f, [255, 255, 255, 255]);

            // Slanted main dark metallic body + dual slanted chevron accent bars
            fill_slanted_rect(&mut buf, w, h, cx, cy, cw, ch, skew, cfg.bg_color);
            let bar = (10.0 * s).round().max(3.0) as i32;
            fill_slanted_rect(&mut buf, w, h, cx, cy, bar, ch, skew, cfg.accent_color);
            fill_slanted_rect(&mut buf, w, h, cx + bar + (4.0 * s).max(1.0) as i32, cy, (4.0 * s).max(2.0) as i32, ch, skew, cfg.secondary_color);
            fill_slanted_rect(&mut buf, w, h, cx, cy + ch - (4.0 * s).round().max(2.0) as i32, cw, (4.0 * s).round().max(2.0) as i32, skew, cfg.accent_color);

            let mut bn_logo_off = 0_i32;
            if !cfg.primary_image_path.is_empty() {
                let lsz = (ch - (16.0 * s) as i32).max(16);
                if blit_logo_from_path(&mut buf, w, h, cx + bar + (16.0 * s) as i32, cy + (8.0 * s) as i32, lsz, lsz, &cfg.primary_image_path) {
                    bn_logo_off = lsz + (12.0 * s) as i32;
                }
            }
            let hf = (30.0 * s).clamp(8.0, 44.0);
            let sf = (19.0 * s).clamp(5.5, 28.0);
            draw_text(&mut buf, w, h, &cfg.title, (cx + bar + bn_logo_off + (24.0 * s) as i32) as f32, cy as f32 + ch as f32 * 0.46, hf, cfg.text_color);
            draw_text(&mut buf, w, h, &cfg.subtitle, (cx + bar + bn_logo_off + (24.0 * s) as i32) as f32, cy as f32 + ch as f32 * 0.80, sf, [220, 224, 236, 255]);
        }
        BroadcastGraphicKind::LiveLocationBug => {
            let pad = (32.0 * s).round() as i32;
            let bh = (38.0 * s).round().max(12.0) as i32;
            let live_w = (72.0 * s).round().max(22.0) as i32;
            let tf = (17.0 * s).clamp(6.0, 26.0);
            let loc_w = (measure_text(&cfg.title, tf) + 28.0 * s).round().max(48.0) as i32;
            let total_w = live_w + loc_w;
            let bx = if cfg.align_right { w as i32 - total_w - pad } else { pad };
            let by = pad;

            let pulse = ((time_secs * 2.5).sin() * 0.15 + 0.85) as f32;
            let live_col = [
                (cfg.accent_color[0] as f32 * pulse) as u8,
                cfg.accent_color[1],
                cfg.accent_color[2],
                255,
            ];
            fill_rect(&mut buf, w, h, bx, by, live_w, bh, live_col);
            fill_rect(&mut buf, w, h, bx + live_w, by, loc_w, bh, cfg.bg_color);
            let lw = measure_text(&cfg.badge_text, tf);
            draw_text(&mut buf, w, h, &cfg.badge_text, bx as f32 + (live_w as f32 - lw) * 0.5, by as f32 + bh as f32 * 0.72, tf, [255, 255, 255, 255]);
            draw_text(&mut buf, w, h, &cfg.title, (bx + live_w + (12.0 * s) as i32) as f32, by as f32 + bh as f32 * 0.72, tf, cfg.text_color);

            if !cfg.subtitle.is_empty() {
                let sub_h = (24.0 * s).round().max(8.0) as i32;
                let sub_f = (12.5 * s).clamp(4.5, 19.0);
                fill_rect(&mut buf, w, h, bx, by + bh, total_w, sub_h, [24, 28, 38, 210]);
                draw_text(&mut buf, w, h, &cfg.subtitle, bx as f32 + 10.0 * s, (by + bh) as f32 + sub_h as f32 * 0.72, sub_f, [200, 206, 222, 255]);
            }
        }
        BroadcastGraphicKind::OtsBox => {
            let bw = (w as f32 * 0.34).round() as i32;
            let bh = (h as f32 * 0.46).round() as i32;
            let pad = (40.0 * s).round() as i32;
            let bx = if cfg.align_right { w as i32 - bw - pad } else { pad };
            let by = (h as f32 * 0.14).round() as i32;

            fill_rect(&mut buf, w, h, bx, by, bw, bh, cfg.bg_color);
            let hdr_h = (42.0 * s).round().max(12.0) as i32;
            fill_rect(&mut buf, w, h, bx, by, bw, hdr_h, cfg.accent_color);
            let bf = (16.5 * s).clamp(5.5, 25.0);
            draw_text(&mut buf, w, h, &cfg.badge_text, bx as f32 + 14.0 * s, by as f32 + hdr_h as f32 * 0.70, bf, [255, 255, 255, 255]);

            let tf = (21.0 * s).clamp(6.5, 32.0);
            draw_text(&mut buf, w, h, &cfg.title, bx as f32 + 14.0 * s, (by + hdr_h) as f32 + 30.0 * s, tf, cfg.secondary_color);

            let mut iy = by + hdr_h + (52.0 * s).round() as i32;
            let step = (42.0 * s).round().max(12.0) as i32;
            let pf = (16.5 * s).clamp(5.5, 24.0);
            for (num, text) in cfg.stats.iter().take(5) {
                fill_rect(&mut buf, w, h, bx + (14.0 * s) as i32, iy, (28.0 * s).max(8.0) as i32, (24.0 * s).max(8.0) as i32, cfg.accent_color);
                draw_text(&mut buf, w, h, num, bx as f32 + 18.0 * s, iy as f32 + 17.0 * s, pf * 0.85, [255, 255, 255, 255]);
                draw_text(&mut buf, w, h, text, bx as f32 + 50.0 * s, iy as f32 + 18.0 * s, pf, cfg.text_color);
                iy += step;
            }
        }
        BroadcastGraphicKind::Nameplate => {
            let cw = (w as f32 * 0.44).round() as i32;
            let ch = (88.0 * s).round().max(24.0) as i32;
            let cx = if cfg.align_right {
                w as i32 - cw - (48.0 * s).round() as i32
            } else {
                (48.0 * s).round() as i32
            };
            let cy = h as i32 - ch - (52.0 * s).round() as i32;

            fill_rect(&mut buf, w, h, cx, cy, cw, ch, cfg.bg_color);
            let bar = (6.0 * s).round().max(2.0) as i32;
            fill_rect(&mut buf, w, h, cx, cy, bar, ch, cfg.accent_color);

            let pill_f = (12.5 * s).clamp(4.5, 19.0);
            let pill_w = (measure_text(&cfg.badge_text, pill_f) + 16.0 * s).round().max(24.0) as i32;
            let pill_h = (20.0 * s).round().max(7.0) as i32;
            let mut np_logo_off = 0_i32;
            if !cfg.primary_image_path.is_empty() {
                let lsz = (ch - (14.0 * s) as i32).max(16);
                if blit_logo_from_path(&mut buf, w, h, cx + bar + (10.0 * s) as i32, cy + (7.0 * s) as i32, lsz, lsz, &cfg.primary_image_path) {
                    np_logo_off = lsz + (10.0 * s) as i32;
                }
            }
            let tx = cx + bar + np_logo_off + (14.0 * s).round() as i32;
            fill_rect(&mut buf, w, h, tx, cy + (10.0 * s) as i32, pill_w, pill_h, cfg.accent_color);
            draw_text(&mut buf, w, h, &cfg.badge_text, tx as f32 + 8.0 * s, cy as f32 + 10.0 * s + pill_h as f32 * 0.76, pill_f, [18, 20, 26, 255]);

            if !cfg.secondary_text.is_empty() {
                draw_text(&mut buf, w, h, &cfg.secondary_text, (tx + pill_w + (10.0 * s) as i32) as f32, cy as f32 + 10.0 * s + pill_h as f32 * 0.76, pill_f * 1.05, cfg.secondary_color);
            }

            let nf = (26.0 * s).clamp(7.0, 38.0);
            let sf = (15.5 * s).clamp(5.0, 23.0);
            draw_text(&mut buf, w, h, &cfg.title, tx as f32, cy as f32 + ch as f32 * 0.62, nf, cfg.text_color);
            draw_text(&mut buf, w, h, &cfg.subtitle, tx as f32, cy as f32 + ch as f32 * 0.88, sf, [196, 202, 218, 255]);
        }
        BroadcastGraphicKind::TopicTracker => {
            let bw = (w as f32 * 0.26).round() as i32;
            let row_h = (32.0 * s).round().max(10.0) as i32;
            let hdr_h = (34.0 * s).round().max(10.0) as i32;
            let bh = hdr_h + (cfg.stats.len().max(1) as i32) * row_h + (10.0 * s) as i32;
            let pad = (28.0 * s).round() as i32;
            let bx = if cfg.align_right { w as i32 - bw - pad } else { pad };
            let by = pad;

            fill_rect(&mut buf, w, h, bx, by, bw, bh, cfg.bg_color);
            fill_rect(&mut buf, w, h, bx, by, bw, hdr_h, [28, 34, 48, 245]);
            let bf = (14.5 * s).clamp(5.0, 22.0);
            draw_text(&mut buf, w, h, &cfg.badge_text, bx as f32 + 12.0 * s, by as f32 + hdr_h as f32 * 0.70, bf, cfg.accent_color);

            let rf = (14.5 * s).clamp(5.0, 22.0);
            for (idx, (num, topic)) in cfg.stats.iter().enumerate() {
                let ry = by + hdr_h + (4.0 * s) as i32 + idx as i32 * row_h;
                let active = idx == cfg.active_index;
                if active {
                    fill_rect(&mut buf, w, h, bx + 4, ry, bw - 8, row_h - 3, cfg.accent_color);
                }
                let col = if active { [18, 20, 26, 255] } else { [204, 210, 224, 255] };
                draw_text(&mut buf, w, h, &format!("{num}  {topic}"), bx as f32 + 12.0 * s, ry as f32 + row_h as f32 * 0.66, rf, col);
            }
        }
        BroadcastGraphicKind::MultiCamFrame => {
            fill_rect(&mut buf, w, h, 0, 0, w as i32, h as i32, cfg.bg_color);
            let hdr_h = (44.0 * s).round().max(12.0) as i32;
            let pad = (24.0 * s).round() as i32;
            let gap = (18.0 * s).round() as i32;
            let border = (4.0 * s).round().max(2.0) as i32;

            let bf = (18.0 * s).clamp(6.0, 28.0);
            draw_text(&mut buf, w, h, &cfg.badge_text, pad as f32, hdr_h as f32 * 0.72, bf, cfg.accent_color);

            let (cols, rows) = if cfg.four_up_grid { (2, 2) } else { (2, 1) };
            let avail_w = w as i32 - pad * 2 - gap * (cols - 1);
            let avail_h = h as i32 - hdr_h - pad * 2 - gap * (rows - 1);
            let cell_w = (avail_w / cols).max(20);
            let cell_h = (avail_h / rows).max(20);
            let labels = [&cfg.title, &cfg.subtitle, "CAM 3", "CAM 4"];

            for r in 0..rows {
                for c in 0..cols {
                    let idx = (r * cols + c) as usize;
                    let fx = pad + c * (cell_w + gap);
                    let fy = hdr_h + pad + r * (cell_h + gap);
                    fill_rect(&mut buf, w, h, fx - border, fy - border, cell_w + border * 2, cell_h + border * 2, cfg.accent_color);
                    for py in fy.max(0)..(fy + cell_h).min(h as i32) {
                        for px in fx.max(0)..(fx + cell_w).min(w as i32) {
                            let off = ((py as u32 * w + px as u32) * 4) as usize;
                            buf[off..off + 4].copy_from_slice(&[0, 0, 0, 0]);
                        }
                    }
                    let lbl = labels.get(idx).copied().unwrap_or("CAM");
                    let lf = (14.0 * s).clamp(5.0, 22.0);
                    let lw = (measure_text(lbl, lf) + 18.0 * s).round().max(28.0) as i32;
                    let lh = (24.0 * s).round().max(8.0) as i32;
                    fill_rect(&mut buf, w, h, fx + 6, fy + cell_h - lh - 6, lw, lh, [16, 19, 26, 220]);
                    draw_text(&mut buf, w, h, lbl, (fx + 14) as f32, (fy + cell_h - 6) as f32 - lh as f32 * 0.28, lf, [255, 255, 255, 255]);
                }
            }
        }
    }

    buf
}

fn format_hms(secs: f64) -> String {
    let neg = secs < 0.0;
    let total = secs.abs() as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    let prefix = if neg { "-" } else { "" };
    if h > 0 {
        format!("{prefix}{h:02}:{m:02}:{s:02}")
    } else {
        format!("{prefix}{m:02}:{s:02}")
    }
}

pub fn fill_rect(buf: &mut [u8], w: u32, h: u32, rx: i32, ry: i32, rw: i32, rh: i32, col: [u8; 4]) {
    if w == 0 || h == 0 || rw <= 0 || rh <= 0 {
        return;
    }
    let x0 = rx.clamp(0, w as i32) as u32;
    let y0 = ry.clamp(0, h as i32) as u32;
    let x1 = rx.saturating_add(rw).clamp(0, w as i32) as u32;
    let y1 = ry.saturating_add(rh).clamp(0, h as i32) as u32;
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let sa = col[3] as f32 / 255.0;
    for y in y0..y1 {
        for x in x0..x1 {
            let i = ((y * w + x) * 4) as usize;
            alpha_blend_pixel(&mut buf[i..i + 4], col, sa);
        }
    }
}

/// Slanted parallelogram broadcast graphic fill (`skew_px` shifts top edge right relative to bottom)
pub fn fill_slanted_rect(
    buf: &mut [u8],
    w: u32,
    h: u32,
    rx: i32,
    ry: i32,
    rw: i32,
    rh: i32,
    skew_px: i32,
    col: [u8; 4],
) {
    if w == 0 || h == 0 || rw <= 0 || rh <= 0 {
        return;
    }
    let y0 = ry.clamp(0, h as i32);
    let y1 = ry.saturating_add(rh).clamp(0, h as i32);
    if y0 >= y1 {
        return;
    }
    let sa = col[3] as f32 / 255.0;
    let denom = (rh.max(1)) as f32;
    for y in y0..y1 {
        let t = 1.0 - ((y - ry) as f32 / denom);
        let shift = (skew_px as f32 * t).round() as i32;
        let x0 = (rx + shift).clamp(0, w as i32) as u32;
        let x1 = (rx + shift + rw).clamp(0, w as i32) as u32;
        if x0 >= x1 {
            continue;
        }
        for x in x0..x1 {
            let i = ((y as u32 * w + x) * 4) as usize;
            alpha_blend_pixel(&mut buf[i..i + 4], col, sa);
        }
    }
}

/// Smooth vertical metallic/broadcast gradient rectangle fill
pub fn fill_gradient_rect(
    buf: &mut [u8],
    w: u32,
    h: u32,
    rx: i32,
    ry: i32,
    rw: i32,
    rh: i32,
    c_top: [u8; 4],
    c_bot: [u8; 4],
) {
    if w == 0 || h == 0 || rw <= 0 || rh <= 0 {
        return;
    }
    let x0 = rx.clamp(0, w as i32) as u32;
    let x1 = rx.saturating_add(rw).clamp(0, w as i32) as u32;
    let y0 = ry.clamp(0, h as i32);
    let y1 = ry.saturating_add(rh).clamp(0, h as i32);
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let denom = (rh.max(1)) as f32;
    for y in y0..y1 {
        let t = ((y - ry) as f32 / denom).clamp(0.0, 1.0);
        let col = [
            (c_top[0] as f32 + (c_bot[0] as f32 - c_top[0] as f32) * t) as u8,
            (c_top[1] as f32 + (c_bot[1] as f32 - c_top[1] as f32) * t) as u8,
            (c_top[2] as f32 + (c_bot[2] as f32 - c_top[2] as f32) * t) as u8,
            (c_top[3] as f32 + (c_bot[3] as f32 - c_top[3] as f32) * t) as u8,
        ];
        let sa = col[3] as f32 / 255.0;
        for x in x0..x1 {
            let i = ((y as u32 * w + x) * 4) as usize;
            alpha_blend_pixel(&mut buf[i..i + 4], col, sa);
        }
    }
}

pub fn measure_text(text: &str, px_size: f32) -> f32 {
    if let Some(font) = load_font() {
        let scaled = font.as_scaled(PxScale::from(px_size));
        let mut width = 0.0_f32;
        for ch in text.chars() {
            width += scaled.h_advance(font.glyph_id(ch));
        }
        width
    } else {
        text.len() as f32 * px_size * 0.55
    }
}

pub fn draw_text(
    buf: &mut [u8],
    w: u32,
    h: u32,
    text: &str,
    x_start: f32,
    y_baseline: f32,
    px_size: f32,
    col: [u8; 4],
) {
    let Some(font) = load_font() else {
        return;
    };
    let scale = PxScale::from(px_size);
    let scaled = font.as_scaled(scale);
    let mut pen_x = x_start;
    let base_alpha = col[3] as f32 / 255.0;

    for ch in text.chars() {
        let gid = font.glyph_id(ch);
        let glyph = gid.with_scale_and_position(scale, ab_glyph::point(pen_x, y_baseline));
        if let Some(outlined) = font.outline_glyph(glyph) {
            let bb = outlined.px_bounds();
            outlined.draw(|gx, gy, cov| {
                let px = bb.min.x as i32 + gx as i32;
                let py = bb.min.y as i32 + gy as i32;
                if px >= 0 && py >= 0 && px < w as i32 && py < h as i32 {
                    let i = ((py as u32 * w + px as u32) * 4) as usize;
                    alpha_blend_pixel(&mut buf[i..i + 4], col, cov * base_alpha);
                }
            });
        }
        pen_x += scaled.h_advance(gid);
    }
}

#[inline]
fn alpha_blend_pixel(dst: &mut [u8], src: [u8; 4], sa: f32) {
    if sa <= 0.001 {
        return;
    }
    let da = dst[3] as f32 / 255.0;
    let out_a = sa + da * (1.0 - sa);
    if out_a > 0.001 {
        let inv = 1.0 - sa;
        dst[0] = ((src[0] as f32 * sa + dst[0] as f32 * da * inv) / out_a).clamp(0.0, 255.0) as u8;
        dst[1] = ((src[1] as f32 * sa + dst[1] as f32 * da * inv) / out_a).clamp(0.0, 255.0) as u8;
        dst[2] = ((src[2] as f32 * sa + dst[2] as f32 * da * inv) / out_a).clamp(0.0, 255.0) as u8;
        dst[3] = (out_a * 255.0).clamp(0.0, 255.0) as u8;
    }
}

static OVERLAY_IMG_CACHE: OnceLock<RwLock<HashMap<String, Option<(Vec<u8>, u32, u32)>>>> = OnceLock::new();

/// Fast cached PNG/JPG/WEBP loader + aspect-ratio-preserving alpha-blended blit for logos & player photos.
pub fn blit_logo_from_path(
    buf: &mut [u8],
    w: u32,
    h: u32,
    rx: i32,
    ry: i32,
    rw: i32,
    rh: i32,
    path: &str,
) -> bool {
    if path.trim().is_empty() || rw <= 1 || rh <= 1 || w == 0 || h == 0 {
        return false;
    }
    let cache = OVERLAY_IMG_CACHE.get_or_init(|| RwLock::new(HashMap::new()));
    let img_opt = {
        let guard = cache.read();
        guard.get(path).cloned()
    };
    let loaded = match img_opt {
        Some(v) => v,
        None => {
            let decoded = image::open(path).ok().map(|im| {
                // Downscale logos & player photos to max 256x256 on load (saves >95% RAM for 4K PNGs)
                let im = if im.width() > 256 || im.height() > 256 {
                    im.resize(256, 256, image::imageops::FilterType::Triangle)
                } else {
                    im
                };
                let rgba = im.to_rgba8();
                let (iw, ih) = rgba.dimensions();
                (rgba.into_raw(), iw, ih)
            });
            let mut wg = cache.write();
            if wg.len() >= 24 {
                wg.clear();
            }
            wg.insert(path.to_string(), decoded.clone());
            decoded
        }
    };
    let Some((src, iw, ih)) = loaded else {
        return false;
    };
    if iw == 0 || ih == 0 {
        return false;
    }
    let sc = (rw as f32 / iw as f32).min(rh as f32 / ih as f32);
    let dw = ((iw as f32 * sc).round() as i32).clamp(1, rw);
    let dh = ((ih as f32 * sc).round() as i32).clamp(1, rh);
    let ox = rx + (rw - dw) / 2;
    let oy = ry + (rh - dh) / 2;
    for dy in 0..dh {
        let py = oy + dy;
        if py < 0 || py >= h as i32 {
            continue;
        }
        let sy = (((dy as f32 / dh as f32) * ih as f32) as u32).min(ih - 1);
        for dx in 0..dw {
            let px = ox + dx;
            if px < 0 || px >= w as i32 {
                continue;
            }
            let sx = (((dx as f32 / dw as f32) * iw as f32) as u32).min(iw - 1);
            let si = ((sy * iw + sx) * 4) as usize;
            let di = ((py as u32 * w + px as u32) * 4) as usize;
            let pix = [src[si], src[si + 1], src[si + 2], src[si + 3]];
            alpha_blend_pixel(&mut buf[di..di + 4], pix, pix[3] as f32 / 255.0);
        }
    }
    true
}
