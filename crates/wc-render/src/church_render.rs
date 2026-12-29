use crate::widgets::{
    blit_logo_from_path, draw_text, fill_gradient_rect, fill_rect, fill_slanted_rect, measure_text,
    render_solid_color,
};
use wc_core::{ChurchSlideContent, ChurchTheme, ChurchThemeLayout, SolidColorConfig};

/// Render a Church Presentation slide onto an RGBA buffer at arbitrary resolution (`w x h`).
/// - For full-screen Projector themes: renders the full animated/static backdrop + wrapped typography + branding.
/// - For Livestream Transparent Lower-Third / Broadcast Scripture themes: keeps the rest of the frame
///   **fully alpha-transparent (`a = 0`)** so it composites cleanly over live cameras in `CompositorEngine`!
/// - For imported PowerPoint/ODP/PDF slide images: scales and letterboxes with aspect ratio preserved.
pub fn render_church_slide(
    w: u32,
    h: u32,
    slide: &ChurchSlideContent,
    theme: &ChurchTheme,
    time_secs: f64,
    slide_image_rgba: Option<(&[u8], u32, u32)>,
) -> Vec<u8> {
    let mut buf = vec![0u8; (w * h * 4) as usize];
    if w == 0 || h == 0 {
        return buf;
    }

    // Imported PPTX / ODP / PDF / Image slide: preserve exact aspect ratio
    if let Some((img_rgba, iw, ih)) = slide_image_rgba {
        if iw > 0 && ih > 0 && img_rgba.len() >= (iw * ih * 4) as usize {
            if !theme.layout.is_transparent_overlay() {
                fill_rect(&mut buf, w, h, 0, 0, w as i32, h as i32, [0, 0, 0, 255]);
            }
            let scale = (w as f32 / iw as f32).min(h as f32 / ih as f32);
            let dst_w = ((iw as f32 * scale).round() as u32).clamp(1, w);
            let dst_h = ((ih as f32 * scale).round() as u32).clamp(1, h);
            let ox = (w - dst_w) / 2;
            let oy = (h - dst_h) / 2;
            for dy in 0..dst_h {
                let sy = ((dy as f32 / dst_h as f32) * ih as f32) as u32;
                let sy = sy.min(ih - 1);
                for dx in 0..dst_w {
                    let sx = ((dx as f32 / dst_w as f32) * iw as f32) as u32;
                    let sx = sx.min(iw - 1);
                    let si = ((sy * iw + sx) * 4) as usize;
                    let di = (((oy + dy) * w + (ox + dx)) * 4) as usize;
                    buf[di..di + 4].copy_from_slice(&img_rgba[si..si + 4]);
                }
            }
            return buf;
        }
    }

    let s = (w as f32 / 1280.0).max(0.14);

    if theme.layout.is_transparent_overlay() {
        let fsize = (theme.font_size * s).clamp(9.0, 64.0);
        let bg_a = (theme.bg_opacity.clamp(0.0, 1.0) * 255.0) as u8;
        let bg_col = [theme.bg_color1[0], theme.bg_color1[1], theme.bg_color1[2], bg_a];
        let bg_col2 = [theme.bg_color2[0], theme.bg_color2[1], theme.bg_color2[2], bg_a];

        match theme.layout {
            ChurchThemeLayout::CinemaSubtitleOverlay => {
                // Pure cinema subtitles with crisp black outline/shadow & ZERO box — 100% camera visible!
                let pad_x = (w as f32 * theme.margin_x.clamp(0.04, 0.18)).round() as i32;
                let max_text_w = (w as f32 - pad_x as f32 * 2.0).max(60.0);
                let lines = wrap_text(&slide.body, fsize, max_text_w, 3);
                let line_h = fsize * 1.28;
                let total_h = lines.len().max(1) as f32 * line_h;
                let mut cy = (h as f32 - total_h - 46.0 * s).max(16.0 * s);
                if theme.show_reference && !slide.reference.is_empty() {
                    let rf = (fsize * 0.58).clamp(8.0, 30.0);
                    let rw = measure_text(&slide.reference, rf);
                    let rx = (w as f32 - rw) * 0.5;
                    draw_text(&mut buf, w, h, &slide.reference, rx + 2.0 * s, cy - 8.0 * s + 2.0 * s, rf, [0, 0, 0, 230]);
                    draw_text(&mut buf, w, h, &slide.reference, rx, cy - 8.0 * s, rf, theme.reference_color);
                }
                for line in &lines {
                    let lw = measure_text(line, fsize);
                    let tx = (w as f32 - lw) * 0.5;
                    for (ox, oy) in [(-2.0, 0.0), (2.0, 0.0), (0.0, -2.0), (0.0, 2.5), (2.5, 2.5)] {
                        draw_text(&mut buf, w, h, line, tx + ox * s, cy + fsize * 0.86 + oy * s, fsize, [0, 0, 0, 215]);
                    }
                    draw_text(&mut buf, w, h, line, tx, cy + fsize * 0.86, fsize, theme.text_color);
                    cy += line_h;
                }
                return buf;
            }
            ChurchThemeLayout::GradientFadeLowerThird => {
                // Soft vertical fade from transparent (0) -> dark translucent band at bottom edge
                let pad_x = (w as f32 * theme.margin_x.clamp(0.04, 0.16)).round() as i32;
                let max_text_w = (w as f32 - pad_x as f32 * 2.0).max(60.0);
                let lines = wrap_text(&slide.body, fsize, max_text_w, 3);
                let line_h = fsize * 1.28;
                let band_h = ((lines.len().max(1) as f32 * line_h + 76.0 * s).round() as i32)
                    .clamp((80.0 * s) as i32, (h as f32 * 0.36) as i32);
                let band_y = (h as i32 - band_h).max(0);
                fill_gradient_rect(
                    &mut buf,
                    w,
                    h,
                    0,
                    band_y,
                    w as i32,
                    band_h,
                    [theme.bg_color1[0], theme.bg_color1[1], theme.bg_color1[2], 0],
                    bg_col,
                );
                let mut cy = (h as f32 - lines.len().max(1) as f32 * line_h - 32.0 * s).max(band_y as f32 + 12.0 * s);
                if theme.show_reference && !slide.reference.is_empty() {
                    let rf = (fsize * 0.58).clamp(8.0, 28.0);
                    let rw = measure_text(&slide.reference, rf);
                    let rx = (w as f32 - rw) * 0.5;
                    draw_text(&mut buf, w, h, &slide.reference, rx, cy - 8.0 * s, rf, theme.reference_color);
                    fill_rect(&mut buf, w, h, (rx - 14.0 * s) as i32, (cy - 4.0 * s) as i32, (rw + 28.0 * s) as i32, (2.0 * s).max(1.0) as i32, theme.accent_color);
                }
                for line in &lines {
                    let lw = measure_text(line, fsize);
                    let tx = (w as f32 - lw) * 0.5;
                    draw_text(&mut buf, w, h, line, tx + 2.0 * s, cy + fsize * 0.88 + 2.0 * s, fsize, [0, 0, 0, 190]);
                    draw_text(&mut buf, w, h, line, tx, cy + fsize * 0.88, fsize, theme.text_color);
                    cy += line_h;
                }
                return buf;
            }
            ChurchThemeLayout::SlantedLowerThird => {
                // Sleek slanted broadcast parallelogram ribbon + angled top reference tab
                let pad_x = (w as f32 * theme.margin_x.clamp(0.03, 0.16)).round() as i32;
                let box_w = (w as i32 - pad_x * 2).max(80);
                let skew = (18.0 * s).round().max(4.0) as i32;
                let max_text_w = (box_w as f32 - 58.0 * s).max(40.0);
                let lines = wrap_text(&slide.body, fsize, max_text_w, 3);
                let line_h = fsize * 1.26;
                let box_h = ((lines.len().max(1) as f32 * line_h + 26.0 * s).round() as i32)
                    .clamp((54.0 * s) as i32, (h as f32 * 0.30) as i32);
                let box_y = (h as i32 - box_h - (28.0 * s).round() as i32).max(20);

                if theme.show_reference && !slide.reference.is_empty() {
                    let rf = (fsize * 0.58).clamp(8.0, 26.0);
                    let tab_h = (rf * 1.48).round().max(12.0) as i32;
                    let tab_w = (measure_text(&slide.reference, rf) + 34.0 * s).round().max(64.0) as i32;
                    fill_slanted_rect(&mut buf, w, h, pad_x + skew / 2, box_y - tab_h, tab_w, tab_h, skew / 2, theme.accent_color);
                    draw_text(&mut buf, w, h, &slide.reference, (pad_x + skew / 2) as f32 + 14.0 * s, box_y as f32 - tab_h as f32 * 0.26, rf, theme.reference_color);
                }
                fill_slanted_rect(&mut buf, w, h, pad_x, box_y, box_w, box_h, skew, bg_col);
                let bar = (9.0 * s).round().max(3.0) as i32;
                fill_slanted_rect(&mut buf, w, h, pad_x, box_y, bar, box_h, skew, theme.accent_color);
                fill_slanted_rect(&mut buf, w, h, pad_x, box_y + box_h - (3.0 * s).max(1.0) as i32, box_w, (3.0 * s).max(1.0) as i32, skew, theme.accent_color);

                let mut cy = box_y as f32 + 12.0 * s;
                let mut logo_off = 0_i32;
                if !theme.logo_path.is_empty() {
                    let lsz = (box_h - (16.0 * s) as i32).max(16);
                    if blit_logo_from_path(&mut buf, w, h, pad_x + bar + (14.0 * s) as i32, box_y + (8.0 * s) as i32, lsz, lsz, &theme.logo_path) {
                        logo_off = lsz + (12.0 * s) as i32;
                    }
                }
                for line in &lines {
                    let tx = (pad_x + bar + logo_off) as f32 + 22.0 * s;
                    if theme.shadow_enabled {
                        draw_text(&mut buf, w, h, line, tx + 2.0 * s, cy + fsize * 0.86 + 2.0 * s, fsize, [0, 0, 0, 175]);
                    }
                    draw_text(&mut buf, w, h, line, tx, cy + fsize * 0.86, fsize, theme.text_color);
                    cy += line_h;
                }
                return buf;
            }
            ChurchThemeLayout::FloatingPillOverlay => {
                // Clean centered translucent floating glass pill with accent top & bottom hairlines
                let pad_x = (w as f32 * theme.margin_x.clamp(0.06, 0.20)).round() as i32;
                let box_w = (w as i32 - pad_x * 2).max(80);
                let max_text_w = (box_w as f32 - 48.0 * s).max(40.0);
                let lines = wrap_text(&slide.body, fsize, max_text_w, 3);
                let line_h = fsize * 1.28;
                let ref_h = if theme.show_reference && !slide.reference.is_empty() { fsize * 0.85 } else { 0.0 };
                let box_h = ((lines.len().max(1) as f32 * line_h + ref_h + 26.0 * s).round() as i32)
                    .clamp((54.0 * s) as i32, (h as f32 * 0.32) as i32);
                let box_y = (h as i32 - box_h - (26.0 * s).round() as i32).max(8);

                fill_gradient_rect(&mut buf, w, h, pad_x, box_y, box_w, box_h, bg_col, bg_col2);
                fill_rect(&mut buf, w, h, pad_x + (18.0 * s) as i32, box_y, box_w - (36.0 * s) as i32, (3.0 * s).max(1.0) as i32, theme.accent_color);

                let mut cy = box_y as f32 + 12.0 * s;
                if theme.show_reference && !slide.reference.is_empty() {
                    let rf = (fsize * 0.56).clamp(8.0, 26.0);
                    let rw = measure_text(&slide.reference, rf);
                    draw_text(&mut buf, w, h, &slide.reference, pad_x as f32 + (box_w as f32 - rw) * 0.5, cy + rf * 0.9, rf, theme.reference_color);
                    cy += rf + 8.0 * s;
                }
                for line in &lines {
                    let lw = measure_text(line, fsize);
                    let tx = pad_x as f32 + (box_w as f32 - lw) * 0.5;
                    if theme.shadow_enabled {
                        draw_text(&mut buf, w, h, line, tx + 1.8 * s, cy + fsize * 0.86 + 1.8 * s, fsize, [0, 0, 0, 175]);
                    }
                    draw_text(&mut buf, w, h, line, tx, cy + fsize * 0.86, fsize, theme.text_color);
                    cy += line_h;
                }
                return buf;
            }
            ChurchThemeLayout::SideScriptureCard => {
                // Vertical translucent scripture card on lower-left 36% of screen so preacher stays 100% clear!
                let card_w = (w as f32 * 0.36).round().max(120.0) as i32;
                let pad = (32.0 * s).round() as i32;
                let max_text_w = (card_w as f32 - 36.0 * s).max(40.0);
                let lines = wrap_text(&slide.body, fsize, max_text_w, 7);
                let line_h = fsize * 1.28;
                let hdr_h = (36.0 * s).round().max(12.0) as i32;
                let card_h = ((lines.len().max(1) as f32 * line_h + hdr_h as f32 + 28.0 * s).round() as i32)
                    .clamp((90.0 * s) as i32, (h as f32 * 0.68) as i32);
                let card_y = (h as i32 - card_h - pad).max(pad);

                fill_gradient_rect(&mut buf, w, h, pad, card_y, card_w, card_h, bg_col, bg_col2);
                fill_rect(&mut buf, w, h, pad, card_y, card_w, hdr_h, theme.accent_color);
                let rf = (fsize * 0.68).clamp(8.0, 26.0);
                let hdr_lbl = if slide.reference.is_empty() { &slide.title } else { &slide.reference };
                draw_text(&mut buf, w, h, hdr_lbl, pad as f32 + 14.0 * s, card_y as f32 + hdr_h as f32 * 0.72, rf, [16, 18, 24, 255]);

                let mut cy = (card_y + hdr_h) as f32 + 14.0 * s;
                for line in &lines {
                    draw_text(&mut buf, w, h, line, pad as f32 + 16.0 * s, cy + fsize * 0.86, fsize, theme.text_color);
                    cy += line_h;
                }
                return buf;
            }
            ChurchThemeLayout::TopEdgeOverlay => {
                // Slim translucent strip pinned to the TOP edge so pulpit, instruments & lower stage stay clear!
                let pad_x = (w as f32 * theme.margin_x.clamp(0.04, 0.16)).round() as i32;
                let box_w = (w as i32 - pad_x * 2).max(80);
                let max_text_w = (box_w as f32 - 44.0 * s).max(40.0);
                let lines = wrap_text(&slide.body, fsize, max_text_w, 2);
                let line_h = fsize * 1.26;
                let ref_h = if theme.show_reference && !slide.reference.is_empty() { fsize * 0.80 } else { 0.0 };
                let box_h = ((lines.len().max(1) as f32 * line_h + ref_h + 22.0 * s).round() as i32)
                    .clamp((48.0 * s) as i32, (h as f32 * 0.26) as i32);
                let box_y = (16.0 * s).round() as i32;

                fill_gradient_rect(&mut buf, w, h, pad_x, box_y, box_w, box_h, bg_col, bg_col2);
                fill_rect(&mut buf, w, h, pad_x, box_y + box_h - (3.0 * s).max(1.0) as i32, box_w, (3.0 * s).max(1.0) as i32, theme.accent_color);

                let mut cy = box_y as f32 + 10.0 * s;
                if theme.show_reference && !slide.reference.is_empty() {
                    let rf = (fsize * 0.56).clamp(8.0, 24.0);
                    let rw = measure_text(&slide.reference, rf);
                    draw_text(&mut buf, w, h, &slide.reference, pad_x as f32 + (box_w as f32 - rw) * 0.5, cy + rf * 0.9, rf, theme.reference_color);
                    cy += rf + 6.0 * s;
                }
                for line in &lines {
                    let lw = measure_text(line, fsize);
                    let tx = pad_x as f32 + (box_w as f32 - lw) * 0.5;
                    draw_text(&mut buf, w, h, line, tx, cy + fsize * 0.86, fsize, theme.text_color);
                    cy += line_h;
                }
                return buf;
            }
            _ => {}
        }

        // Standard Transparent Lower Third / Broadcast Scripture Overlay
        let pad_x = (w as f32 * theme.margin_x.clamp(0.02, 0.20)).round() as i32;
        let box_w = (w as i32 - pad_x * 2).max(60);
        let max_text_w = (box_w as f32 - 44.0 * s).max(40.0);
        let lines = wrap_text(&slide.body, fsize, max_text_w, 3);
        let line_h = fsize * 1.28;
        let ref_h = if theme.show_reference && !slide.reference.is_empty() {
            fsize * 0.95
        } else {
            0.0
        };
        let box_h = ((lines.len().max(1) as f32 * line_h + ref_h + 28.0 * s).round() as i32)
            .clamp((54.0 * s) as i32, (h as f32 * 0.36) as i32);
        let box_y = (h as i32 - box_h - (28.0 * s).round() as i32).max(4);

        fill_rect(&mut buf, w, h, pad_x, box_y, box_w, box_h, bg_col);
        let bar_w = (7.0 * s).round().max(2.0) as i32;
        fill_rect(&mut buf, w, h, pad_x, box_y, bar_w, box_h, theme.accent_color);
        fill_rect(
            &mut buf,
            w,
            h,
            pad_x,
            box_y,
            box_w,
            (3.0 * s).round().max(1.0) as i32,
            theme.accent_color,
        );

        let mut logo_off = 0_i32;
        if !theme.logo_path.is_empty() {
            let lsz = (box_h - (16.0 * s) as i32).max(16);
            if blit_logo_from_path(&mut buf, w, h, pad_x + bar_w + (10.0 * s) as i32, box_y + (8.0 * s) as i32, lsz, lsz, &theme.logo_path) {
                logo_off = lsz + (12.0 * s) as i32;
            }
        }

        let mut cy = box_y as f32 + 12.0 * s;
        if theme.show_reference && !slide.reference.is_empty() {
            let rf = (fsize * 0.62).clamp(8.0, 32.0);
            let pill_w = (measure_text(&slide.reference, rf) + 20.0 * s).round().max(40.0) as i32;
            let pill_h = (rf * 1.38).round().max(12.0) as i32;
            let pill_x = if theme.align_center {
                pad_x + (box_w - pill_w) / 2
            } else {
                pad_x + bar_w + logo_off + (14.0 * s) as i32
            };
            fill_rect(&mut buf, w, h, pill_x, cy as i32, pill_w, pill_h, theme.accent_color);
            draw_text(
                &mut buf,
                w,
                h,
                &slide.reference,
                pill_x as f32 + 10.0 * s,
                cy + pill_h as f32 * 0.76,
                rf,
                [18, 20, 26, 255],
            );
            cy += pill_h as f32 + 8.0 * s;
        }

        for line in &lines {
            let lw = measure_text(line, fsize);
            let tx = if theme.align_center {
                pad_x as f32 + (box_w as f32 - lw) * 0.5
            } else {
                (pad_x + bar_w + logo_off) as f32 + 16.0 * s
            };
            if theme.shadow_enabled {
                draw_text(&mut buf, w, h, line, tx + 2.0 * s, cy + fsize * 0.88 + 2.0 * s, fsize, [0, 0, 0, 180]);
            }
            draw_text(&mut buf, w, h, line, tx, cy + fsize * 0.88, fsize, theme.text_color);
            cy += line_h;
        }
        return buf;
    }

    // Full-Screen Projector / Sermon / Announcement Theme
    let bg_cfg = SolidColorConfig {
        kind: theme.bg_kind,
        color1: theme.bg_color1,
        color2: theme.bg_color2,
        angle_deg: 135.0,
        motion_speed: 0.75,
        accent_color: theme.accent_color,
    };
    buf = render_solid_color(w, h, &bg_cfg, time_secs);

    // Subtle dark readability vignette band in center
    let mx = (w as f32 * theme.margin_x.clamp(0.04, 0.20)).round() as i32;
    let my = (h as f32 * theme.margin_y.clamp(0.06, 0.22)).round() as i32;
    fill_gradient_rect(
        &mut buf,
        w,
        h,
        mx / 2,
        my / 2,
        w as i32 - mx,
        h as i32 - my,
        [10, 12, 18, 95],
        [10, 12, 18, 125],
    );

    // Optional top Church Branding / Section Header
    let header_txt = if !theme.church_logo_text.is_empty() {
        theme.church_logo_text.as_str()
    } else {
        slide.title.as_str()
    };
    if !header_txt.is_empty() {
        let hf = (18.0 * s).clamp(7.0, 28.0);
        let hw = measure_text(header_txt, hf);
        draw_text(
            &mut buf,
            w,
            h,
            header_txt,
            (w as f32 - hw) * 0.5,
            my as f32 * 0.72,
            hf,
            theme.reference_color,
        );
        fill_rect(
            &mut buf,
            w,
            h,
            (w as i32 - (180.0 * s) as i32) / 2,
            (my as f32 * 0.85) as i32,
            (180.0 * s).max(24.0) as i32,
            (3.0 * s).max(1.0) as i32,
            theme.accent_color,
        );
    }

    // Main Scripture / Lyric Body (word-wrapped & vertically centered)
    let fsize = (theme.font_size * s).clamp(11.0, 88.0);
    let max_text_w = (w as f32 - mx as f32 * 2.0).max(60.0);
    let max_lines = if matches!(theme.layout, ChurchThemeLayout::FullScreenScripture) {
        7
    } else {
        6
    };
    let lines = wrap_text(&slide.body, fsize, max_text_w, max_lines);
    let line_h = fsize * 1.32;
    let total_h = lines.len().max(1) as f32 * line_h;
    let mut y = ((h as f32 - total_h) * 0.5).max(my as f32 + 12.0 * s);

    for line in &lines {
        let lw = measure_text(line, fsize);
        let tx = if theme.align_center {
            (w as f32 - lw) * 0.5
        } else {
            mx as f32
        };
        if theme.shadow_enabled {
            draw_text(&mut buf, w, h, line, tx + 2.5 * s, y + fsize * 0.86 + 2.5 * s, fsize, [0, 0, 0, 195]);
        }
        draw_text(&mut buf, w, h, line, tx, y + fsize * 0.86, fsize, theme.text_color);
        y += line_h;
    }

    // Bottom Reference / Copyright Footer
    if theme.show_reference && !slide.reference.is_empty() {
        let rf = (24.0 * s).clamp(8.0, 36.0);
        let rw = measure_text(&slide.reference, rf);
        let rx = if theme.align_center {
            (w as f32 - rw) * 0.5
        } else {
            mx as f32
        };
        let ry = h as f32 - my as f32 * 0.52;
        if theme.shadow_enabled {
            draw_text(&mut buf, w, h, &slide.reference, rx + 2.0 * s, ry + 2.0 * s, rf, [0, 0, 0, 180]);
        }
        draw_text(&mut buf, w, h, &slide.reference, rx, ry, rf, theme.reference_color);
    }

    buf
}

fn wrap_text(text: &str, fsize: f32, max_w: f32, max_lines: usize) -> Vec<String> {
    let mut out = Vec::new();
    for raw_line in text.lines() {
        let mut cur = String::new();
        for word in raw_line.split_whitespace() {
            let cand = if cur.is_empty() {
                word.to_string()
            } else {
                format!("{cur} {word}")
            };
            if measure_text(&cand, fsize) <= max_w || cur.is_empty() {
                cur = cand;
            } else {
                out.push(cur);
                if out.len() >= max_lines {
                    return out;
                }
                cur = word.to_string();
            }
        }
        if !cur.is_empty() {
            out.push(cur);
            if out.len() >= max_lines {
                return out;
            }
        }
    }
    if out.is_empty() {
        out.push(String::new());
    }
    out
}
