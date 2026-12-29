use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2};
use std::f32::consts::PI;

/// Lelo Stream circular "LS" broadcast logo emblem (top-left of toolbar & Live Broadcast Area watermark)
pub fn paint_w_logo(p: &Painter, center: Pos2, radius: f32, alpha: u8) {
    let bg = Color32::from_rgba_unmultiplied(110, 114, 124, alpha.min(90));
    p.circle_filled(center, radius, bg);

    let r = radius * 0.62;
    let silver = Color32::from_rgba_unmultiplied(226, 230, 238, alpha);
    let gold = Color32::from_rgba_unmultiplied(223, 155, 8, alpha);
    let sw = (radius * 0.20).max(2.0);

    // Crisp silver "L" monogram on the left
    let l_top = Pos2::new(center.x - r * 0.58, center.y - r * 0.58);
    let l_bot = Pos2::new(center.x - r * 0.58, center.y + r * 0.54);
    let l_end = Pos2::new(center.x - r * 0.04, center.y + r * 0.54);
    p.line_segment([l_top, l_bot], Stroke::new(sw, silver));
    p.line_segment([l_bot, l_end], Stroke::new(sw, silver));

    // Golden dynamic broadcast "S" / signal wave on the right
    let s0 = Pos2::new(center.x + r * 0.64, center.y - r * 0.52);
    let s1 = Pos2::new(center.x + r * 0.14, center.y - r * 0.52);
    let s2 = Pos2::new(center.x + r * 0.14, center.y);
    let s3 = Pos2::new(center.x + r * 0.64, center.y);
    let s4 = Pos2::new(center.x + r * 0.64, center.y + r * 0.54);
    let s5 = Pos2::new(center.x + r * 0.10, center.y + r * 0.54);
    p.add(Shape::line(vec![s0, s1, s2, s3, s4, s5], Stroke::new(sw * 0.92, gold)));
}

/// Broadcast antenna / radio waves icon (Stream button) with exact Wirecast 6-level signal strength
/// (`Stream-Off`, `Stream-On-0`..`Stream-On-5` from decompiled `sub_1403d3700`)
pub fn paint_stream_icon_level(p: &Painter, center: Pos2, col: Color32, signal_level: Option<u8>) {
    let top = Pos2::new(center.x, center.y - 1.5);
    let bl = Pos2::new(center.x - 4.4, center.y + 6.5);
    let br = Pos2::new(center.x + 4.4, center.y + 6.5);
    p.line_segment([top, bl], Stroke::new(1.3_f32, col));
    p.line_segment([top, br], Stroke::new(1.3_f32, col));
    p.line_segment(
        [Pos2::new(center.x - 2.5, center.y + 3.2), Pos2::new(center.x + 2.5, center.y + 3.2)],
        Stroke::new(1.1_f32, col),
    );
    p.circle_filled(top, 1.8, col);

    let dim = Color32::from_rgba_unmultiplied(120, 124, 136, 130);
    match signal_level {
        None => {
            // Stream-Off: 2 crisp static arcs
            for &rad in &[5.4_f32, 8.8_f32] {
                paint_arc(p, top, rad, -PI * 0.82, -PI * 0.18, Stroke::new(1.2_f32, col));
            }
        }
        Some(lvl) => {
            // Stream-On-0..5: 3 concentric signal bands lit proportionally to live health (0=none, 5=all)
            let lit_arcs = match lvl {
                0 => 0,
                1..=2 => 1,
                3..=4 => 2,
                _ => 3,
            };
            let radii = [4.4_f32, 7.1_f32, 9.8_f32];
            for (idx, &rad) in radii.iter().enumerate() {
                let c = if idx < lit_arcs { col } else { dim };
                paint_arc(p, top, rad, -PI * 0.82, -PI * 0.18, Stroke::new(1.25_f32, c));
            }
        }
    }
}

/// Record double-circle icon
pub fn paint_record_icon(p: &Painter, center: Pos2, col: Color32, active: bool) {
    p.circle_stroke(center, 7.0, Stroke::new(1.4_f32, col));
    p.circle_filled(center, if active { 4.2 } else { 3.2 }, col);
}

/// ISO / REC stacked badge icon
pub fn paint_iso_icon(p: &Painter, center: Pos2, col: Color32) {
    p.text(
        Pos2::new(center.x, center.y - 3.6),
        Align2::CENTER_CENTER,
        "ISO",
        FontId::proportional(8.5),
        col,
    );
    p.text(
        Pos2::new(center.x, center.y + 4.2),
        Align2::CENTER_CENTER,
        "REC",
        FontId::proportional(7.5),
        col,
    );
}

/// External Monitor / Multi-Viewer icon
pub fn paint_monitor_icon(p: &Painter, center: Pos2, size: f32, col: Color32) {
    let w = size;
    let h = size * 0.68;
    let r = Rect::from_center_size(Pos2::new(center.x, center.y - 1.5), Vec2::new(w, h));
    p.rect_stroke(r, 1.5, Stroke::new(1.2_f32, col), StrokeKind::Inside);
    // Stand stem & base
    p.line_segment(
        [Pos2::new(center.x, r.bottom()), Pos2::new(center.x, r.bottom() + 3.0)],
        Stroke::new(1.2_f32, col),
    );
    p.line_segment(
        [Pos2::new(center.x - w * 0.28, r.bottom() + 3.0), Pos2::new(center.x + w * 0.28, r.bottom() + 3.0)],
        Stroke::new(1.2_f32, col),
    );
}

/// Camera snapshot icon (below Live monitor)
pub fn paint_camera_icon(p: &Painter, center: Pos2, col: Color32) {
    let body = Rect::from_center_size(Pos2::new(center.x, center.y + 0.5), Vec2::new(14.0, 9.5));
    p.rect_filled(body, 1.8, col);
    // Top viewfinder bump
    let bump = Rect::from_center_size(Pos2::new(center.x, center.y - 5.0), Vec2::new(5.5, 2.5));
    p.rect_filled(bump, 1.0, col);
    // Lens cutout
    p.circle_filled(Pos2::new(center.x, center.y + 0.5), 2.8, Color32::from_rgb(38, 41, 48));
    p.circle_filled(Pos2::new(center.x, center.y + 0.5), 1.3, col);
}

/// Pro Studio Monitor Speaker icon (acoustic cabinet, flared driver cone, tweeter ring & sound waves / mute badge)
pub fn paint_speaker_icon(p: &Painter, center: Pos2, col: Color32, muted: bool) {
    let cx = center.x - 0.8;
    let cy = center.y;
    // Beveled enclosure back block
    let cab = Rect::from_min_max(Pos2::new(cx - 6.6, cy - 2.6), Pos2::new(cx - 3.0, cy + 2.6));
    p.rect_filled(cab, 1.1, col);
    // Flared acoustic driver cone
    let cone = vec![
        Pos2::new(cx - 3.2, cy - 2.4),
        Pos2::new(cx + 0.8, cy - 5.6),
        Pos2::new(cx + 1.2, cy - 5.6),
        Pos2::new(cx + 1.2, cy + 5.6),
        Pos2::new(cx + 0.8, cy + 5.6),
        Pos2::new(cx - 3.2, cy + 2.4),
    ];
    p.add(Shape::convex_polygon(cone, col, Stroke::NONE));
    // Crisp dark acoustic bezel line separating cabinet & cone
    p.line_segment(
        [Pos2::new(cx - 3.0, cy - 2.2), Pos2::new(cx - 3.0, cy + 2.2)],
        Stroke::new(0.8_f32, Color32::from_rgba_unmultiplied(28, 30, 36, 170)),
    );

    if muted {
        let ms = Stroke::new(1.65_f32, col);
        p.line_segment(
            [Pos2::new(cx + 3.0, cy - 2.6), Pos2::new(cx + 7.2, cy + 2.6)],
            ms,
        );
        p.line_segment(
            [Pos2::new(cx + 7.2, cy - 2.6), Pos2::new(cx + 3.0, cy + 2.6)],
            ms,
        );
    } else {
        // 3 balanced broadcast sound-wave arcs
        paint_arc(p, Pos2::new(cx + 1.0, cy), 3.1, -PI * 0.32, PI * 0.32, Stroke::new(1.3_f32, col));
        paint_arc(p, Pos2::new(cx + 1.0, cy), 5.3, -PI * 0.37, PI * 0.37, Stroke::new(1.25_f32, col));
        paint_arc(p, Pos2::new(cx + 1.0, cy), 7.5, -PI * 0.40, PI * 0.40, Stroke::new(1.1_f32, Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 185)));
    }
}

/// Pro Studio Monitoring Headphones icon (padded dual-arc headband, yokes & contoured earcups)
pub fn paint_headphones_icon(p: &Painter, center: Pos2, col: Color32) {
    let cx = center.x;
    let cy = center.y;
    // Outer headband + padded top cushion
    paint_arc(p, Pos2::new(cx, cy + 1.0), 6.2, PI * 1.03, PI * 1.97, Stroke::new(1.65_f32, col));
    paint_arc(p, Pos2::new(cx, cy + 0.6), 5.2, PI * 1.24, PI * 1.76, Stroke::new(0.95_f32, Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 155)));
    // Vertical swivel yoke arms
    let yoke = Stroke::new(1.15_f32, col);
    p.line_segment([Pos2::new(cx - 6.1, cy + 0.4), Pos2::new(cx - 6.1, cy + 2.4)], yoke);
    p.line_segment([Pos2::new(cx + 6.1, cy + 0.4), Pos2::new(cx + 6.1, cy + 2.4)], yoke);
    // Outer contoured earcup shells
    let l_shell = Rect::from_center_size(Pos2::new(cx - 5.4, cy + 3.2), Vec2::new(3.2, 5.8));
    let r_shell = Rect::from_center_size(Pos2::new(cx + 5.4, cy + 3.2), Vec2::new(3.2, 5.8));
    p.rect_filled(l_shell, 1.4, col);
    p.rect_filled(r_shell, 1.4, col);
    // Inner acoustic cushion trim lines (studio detail)
    let trim = Stroke::new(0.9_f32, Color32::from_rgba_unmultiplied(28, 30, 36, 175));
    p.line_segment([Pos2::new(cx - 4.4, cy + 1.2), Pos2::new(cx - 4.4, cy + 5.2)], trim);
    p.line_segment([Pos2::new(cx + 4.4, cy + 1.2), Pos2::new(cx + 4.4, cy + 5.2)], trim);
    // Subtle driver badge dots
    let dim_bg = Color32::from_rgba_unmultiplied(28, 30, 36, 140);
    p.circle_filled(Pos2::new(cx - 6.0, cy + 3.2), 0.75, dim_bg);
    p.circle_filled(Pos2::new(cx + 6.0, cy + 3.2), 0.75, dim_bg);
}

/// Gear / Settings icon
pub fn paint_gear_icon(p: &Painter, center: Pos2, radius: f32, col: Color32) {
    let s = Stroke::new((radius * 0.28).max(1.2), col);
    p.circle_stroke(center, radius * 0.56, s);
    for i in 0..8 {
        let ang = (i as f32) * PI * 0.25;
        let inner = center + Vec2::new(ang.cos(), ang.sin()) * (radius * 0.65);
        let outer = center + Vec2::new(ang.cos(), ang.sin()) * radius;
        p.line_segment([inner, outer], Stroke::new((radius * 0.30).max(1.3), col));
    }
}

/// Clear Layer stacked-diamonds icon with tiny red X on top (Wirecast signature)
pub fn paint_clear_layer_icon(p: &Painter, center: Pos2, scale: f32) {
    let stroke = Stroke::new(1.2_f32, Color32::from_rgb(132, 136, 148));
    let w = 13.0 * scale;
    let h = 5.5 * scale;
    for (idx, dy) in [-5.5_f32, 0.0, 5.5].iter().enumerate() {
        let cy = center.y + dy * scale;
        let pts = vec![
            Pos2::new(center.x, cy - h),
            Pos2::new(center.x + w, cy),
            Pos2::new(center.x, cy + h),
            Pos2::new(center.x - w, cy),
            Pos2::new(center.x, cy - h),
        ];
        if idx == 0 {
            p.add(Shape::line(pts, stroke));
            // Tiny red X in top diamond
            let xr = 2.6 * scale;
            let red = Stroke::new(1.4_f32, Color32::from_rgb(220, 62, 46));
            p.line_segment([Pos2::new(center.x - xr, cy - xr * 0.7), Pos2::new(center.x + xr, cy + xr * 0.7)], red);
            p.line_segment([Pos2::new(center.x + xr, cy - xr * 0.7), Pos2::new(center.x - xr, cy + xr * 0.7)], red);
        } else {
            // Lower halves of stacked layers
            p.add(Shape::line(pts[1..=3].to_vec(), stroke));
        }
    }
}

/// Inspector Tab 1: Stacked Layers icon
pub fn paint_tab_layers(p: &Painter, c: Pos2, col: Color32) {
    let s = Stroke::new(1.3_f32, col);
    let w = 9.0;
    let h = 4.0;
    let cy0 = c.y - 4.0;
    p.add(Shape::line(
        vec![
            Pos2::new(c.x, cy0 - h),
            Pos2::new(c.x + w, cy0),
            Pos2::new(c.x, cy0 + h),
            Pos2::new(c.x - w, cy0),
            Pos2::new(c.x, cy0 - h),
        ],
        s,
    ));
    for dy in [0.5_f32, 4.5] {
        let cy = c.y + dy;
        p.add(Shape::line(
            vec![
                Pos2::new(c.x - w, cy),
                Pos2::new(c.x, cy + h),
                Pos2::new(c.x + w, cy),
            ],
            s,
        ));
    }
}

/// Inspector Tab 2: Horizontal Sliders (Video / Shot Layer Properties)
pub fn paint_tab_sliders(p: &Painter, c: Pos2, col: Color32) {
    let s = Stroke::new(1.3_f32, col);
    for (dy, kx) in [(-5.0_f32, -3.0_f32), (0.0, 3.5), (5.0, -1.5)] {
        let y = c.y + dy;
        p.line_segment([Pos2::new(c.x - 8.5, y), Pos2::new(c.x + 8.5, y)], s);
        p.circle_filled(Pos2::new(c.x + kx, y), 2.3, col);
    }
}

/// Inspector Tab 3: Pro Audio Studio Console (3-channel vertical broadcast faders)
pub fn paint_tab_audio(p: &Painter, c: Pos2, col: Color32) {
    let track_col = Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 150);
    let track = Stroke::new(1.35_f32, track_col);
    for (dx, ky) in [(-5.8_f32, -2.2_f32), (0.0, 2.4), (5.8, -3.5)] {
        let x = c.x + dx;
        // Fader slot rail
        p.line_segment([Pos2::new(x, c.y - 7.5), Pos2::new(x, c.y + 7.5)], track);
        // Active lower fill bar
        p.line_segment([Pos2::new(x, c.y + ky), Pos2::new(x, c.y + 7.5)], Stroke::new(2.0_f32, col));
        // Machined horizontal fader cap
        let cap = Rect::from_center_size(Pos2::new(x, c.y + ky), Vec2::new(4.8, 3.0));
        p.rect_filled(cap, 0.8, col);
    }
}

/// Inspector Tab 4: Chroma Key / Video Filters (Person silhouette)
pub fn paint_tab_chroma(p: &Painter, c: Pos2, col: Color32) {
    let s = Stroke::new(1.3_f32, col);
    p.circle_stroke(Pos2::new(c.x, c.y - 4.0), 3.5, s);
    paint_arc(p, Pos2::new(c.x, c.y + 7.5), 7.5, PI * 1.12, PI * 1.88, s);
    p.line_segment([Pos2::new(c.x - 6.8, c.y + 6.8), Pos2::new(c.x + 6.8, c.y + 6.8)], s);
}

/// Inspector Tab 5: Motion / 3D Tilt (Perspective card)
pub fn paint_tab_motion(p: &Painter, c: Pos2, col: Color32) {
    let s = Stroke::new(1.3_f32, col);
    p.add(Shape::line(
        vec![
            Pos2::new(c.x - 3.5, c.y - 7.5),
            Pos2::new(c.x + 6.5, c.y - 6.0),
            Pos2::new(c.x + 3.5, c.y + 7.5),
            Pos2::new(c.x - 6.5, c.y + 6.0),
            Pos2::new(c.x - 3.5, c.y - 7.5),
        ],
        s,
    ));
}

/// Inspector Tab 6: Source Properties (Circle with 3 horizontal dots)
pub fn paint_tab_source(p: &Painter, c: Pos2, col: Color32) {
    let s = Stroke::new(1.3_f32, col);
    p.circle_stroke(c, 8.2, s);
    for dx in [-3.5_f32, 0.0, 3.5] {
        p.circle_filled(Pos2::new(c.x + dx, c.y), 1.3, col);
    }
}

/// GO Button right arrow + AutoLive circle dot (`[ ➡ ○ ]` matching Screenshots 1, 2, 5, 6)
pub fn paint_go_arrow(p: &Painter, center: Pos2, arrow_col: Color32, auto_live: bool) {
    // Solid right-pointing block arrow on left half
    let ax = center.x - 6.0;
    let y = center.y;
    let shaft = Rect::from_min_max(Pos2::new(ax - 7.5, y - 2.2), Pos2::new(ax + 1.5, y + 2.2));
    p.rect_filled(shaft, 0.5, arrow_col);
    let head = vec![
        Pos2::new(ax + 1.0, y - 5.2),
        Pos2::new(ax + 7.2, y),
        Pos2::new(ax + 1.0, y + 5.2),
    ];
    p.add(Shape::convex_polygon(head, arrow_col, Stroke::NONE));

    // Small AutoLive indicator circle on right half
    let dot_c = Pos2::new(center.x + 11.0, y);
    if auto_live {
        p.circle_filled(dot_c, 3.3, Color32::from_rgb(59, 210, 139));
    } else {
        p.circle_stroke(dot_c, 3.0, Stroke::new(1.2_f32, Color32::from_rgb(175, 178, 186)));
    }
}

/// Flip-Flop Swap GO Button (`w4_go_up_flipflop.svg` — opposing arrows ⇄ + AutoLive dot)
pub fn paint_go_flipflop_arrow(p: &Painter, center: Pos2, col: Color32, auto_live: bool) {
    let ax = center.x - 6.0;
    let y = center.y;
    let s = Stroke::new(1.5_f32, col);
    // Top right-pointing arrow
    p.line_segment([Pos2::new(ax - 7.0, y - 3.0), Pos2::new(ax + 5.5, y - 3.0)], s);
    p.add(Shape::convex_polygon(
        vec![
            Pos2::new(ax + 3.0, y - 6.0),
            Pos2::new(ax + 7.5, y - 3.0),
            Pos2::new(ax + 3.0, y),
        ],
        col,
        Stroke::NONE,
    ));
    // Bottom left-pointing arrow
    p.line_segment([Pos2::new(ax - 5.5, y + 3.2), Pos2::new(ax + 7.0, y + 3.2)], s);
    p.add(Shape::convex_polygon(
        vec![
            Pos2::new(ax - 3.0, y + 0.2),
            Pos2::new(ax - 7.5, y + 3.2),
            Pos2::new(ax - 3.0, y + 6.2),
        ],
        col,
        Stroke::NONE,
    ));

    let dot_c = Pos2::new(center.x + 11.0, y);
    if auto_live {
        p.circle_filled(dot_c, 3.3, Color32::from_rgb(59, 210, 139));
    } else {
        p.circle_stroke(dot_c, 3.0, Stroke::new(1.2_f32, Color32::from_rgb(175, 178, 186)));
    }
}

/// Padlock icon (`PadlockLocked.svg` / unlocked)
pub fn paint_padlock_icon(p: &Painter, center: Pos2, locked: bool, col: Color32) {
    let s = Stroke::new(1.2_f32, col);
    let body = Rect::from_center_size(Pos2::new(center.x, center.y + 2.2), Vec2::new(8.5, 6.5));
    p.rect_filled(body, 1.2, col);
    let shackle_c = Pos2::new(center.x + if locked { 0.0 } else { 2.0 }, center.y - 1.2);
    paint_arc(p, shackle_c, 2.8, PI, 2.0 * PI, s);
}

/// Rendezvous People icon (`webrtc_people_icon`)
pub fn paint_people_icon(p: &Painter, center: Pos2, col: Color32) {
    let s = Stroke::new(1.2_f32, col);
    p.circle_stroke(Pos2::new(center.x - 3.0, center.y - 3.5), 2.5, s);
    paint_arc(p, Pos2::new(center.x - 3.0, center.y + 5.5), 5.2, PI * 1.15, PI * 1.85, s);
    p.circle_stroke(Pos2::new(center.x + 3.8, center.y - 2.8), 2.0, s);
    paint_arc(p, Pos2::new(center.x + 3.8, center.y + 5.0), 4.2, PI * 1.2, PI * 1.85, s);
}

/// Replay Mark-In bracket icon (`Mark-In-Out-button.svg`)
pub fn paint_mark_in_icon(p: &Painter, center: Pos2, col: Color32) {
    let s = Stroke::new(1.4_f32, col);
    // [ bracket + play dot
    p.add(Shape::line(
        vec![
            Pos2::new(center.x - 2.0, center.y - 5.5),
            Pos2::new(center.x - 6.5, center.y - 5.5),
            Pos2::new(center.x - 6.5, center.y + 5.5),
            Pos2::new(center.x - 2.0, center.y + 5.5),
        ],
        s,
    ));
    p.add(Shape::line(
        vec![
            Pos2::new(center.x + 2.0, center.y - 5.5),
            Pos2::new(center.x + 6.5, center.y - 5.5),
            Pos2::new(center.x + 6.5, center.y + 5.5),
            Pos2::new(center.x + 2.0, center.y + 5.5),
        ],
        s,
    ));
    p.circle_filled(center, 2.3, col);
}

/// Replay rewind loop arrow icon (`Replay-button.svg`)
pub fn paint_replay_icon(p: &Painter, center: Pos2, col: Color32) {
    let s = Stroke::new(1.35_f32, col);
    paint_arc(p, center, 5.8, -PI * 0.65, PI * 1.15, s);
    // Arrowhead at top-left
    let tip = Pos2::new(center.x - 4.0, center.y - 5.2);
    p.add(Shape::convex_polygon(
        vec![
            tip,
            Pos2::new(tip.x + 4.5, tip.y - 1.5),
            Pos2::new(tip.x + 2.8, tip.y + 3.2),
        ],
        col,
        Stroke::NONE,
    ));
}

/// Circular `(+)` Add Shot button inside Master Layer rows (Screenshots 4 & 6)
pub fn paint_add_shot_circle(p: &Painter, center: Pos2, hovered: bool) {
    let col = if hovered {
        Color32::from_rgb(223, 155, 8)
    } else {
        Color32::from_rgb(122, 126, 138)
    };
    let s = Stroke::new(1.3_f32, col);
    p.circle_stroke(center, 11.0, s);
    p.line_segment([Pos2::new(center.x - 5.0, center.y), Pos2::new(center.x + 5.0, center.y)], s);
    p.line_segment([Pos2::new(center.x, center.y - 5.0), Pos2::new(center.x, center.y + 5.0)], s);
}

/// Wirecast Preview selection bounding box + 8 white handles + center rotation wheel `(×)──○`
pub fn paint_preview_transform_gizmo(p: &Painter, vp_rect: Rect) {
    let white = Color32::from_rgba_unmultiplied(235, 238, 244, 210);
    let s = Stroke::new(1.0_f32, white);
    p.rect_stroke(vp_rect, 0.0, s, StrokeKind::Inside);

    // 8 resize handles (4 corners + 4 midpoints)
    let pts = [
        vp_rect.left_top(),
        Pos2::new(vp_rect.center().x, vp_rect.top()),
        vp_rect.right_top(),
        Pos2::new(vp_rect.right(), vp_rect.center().y),
        vp_rect.right_bottom(),
        Pos2::new(vp_rect.center().x, vp_rect.bottom()),
        vp_rect.left_bottom(),
        Pos2::new(vp_rect.left(), vp_rect.center().y),
    ];
    for pt in pts {
        let hr = Rect::from_center_size(pt, Vec2::splat(5.0));
        p.rect_filled(hr, 0.0, Color32::WHITE);
        p.rect_stroke(hr, 0.0, Stroke::new(1.0_f32, Color32::BLACK), StrokeKind::Outside);
    }

    // Center rotation/pivot gizmo: circle with small X and right handle stem `(×)──○`
    let c = vp_rect.center();
    p.circle_stroke(c, 13.0, Stroke::new(1.1_f32, Color32::from_rgba_unmultiplied(240, 242, 248, 200)));
    p.line_segment([Pos2::new(c.x - 2.5, c.y - 2.5), Pos2::new(c.x + 2.5, c.y + 2.5)], s);
    p.line_segment([Pos2::new(c.x + 2.5, c.y - 2.5), Pos2::new(c.x - 2.5, c.y + 2.5)], s);
    p.line_segment([Pos2::new(c.x + 13.0, c.y), Pos2::new(c.x + 25.0, c.y)], s);
    p.circle_stroke(Pos2::new(c.x + 27.5, c.y), 2.6, s);
}

fn paint_arc(p: &Painter, center: Pos2, radius: f32, start_ang: f32, end_ang: f32, stroke: Stroke) {
    let steps = 14;
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let a = start_ang + (end_ang - start_ang) * t;
        pts.push(Pos2::new(center.x + a.cos() * radius, center.y + a.sin() * radius));
    }
    p.add(Shape::line(pts, stroke));
}

/// Crisp 3-vertex vector downward caret (replaces Unicode `▾` so it never renders as a tofu box)
pub fn paint_caret_down(p: &Painter, center: Pos2, col: Color32) {
    p.add(Shape::convex_polygon(
        vec![
            Pos2::new(center.x - 3.6, center.y - 1.8),
            Pos2::new(center.x + 3.6, center.y - 1.8),
            Pos2::new(center.x, center.y + 2.4),
        ],
        col,
        Stroke::NONE,
    ));
}

/// Crisp 3-vertex vector right caret (for collapsed tree sections)
#[allow(dead_code)]
pub fn paint_caret_right(p: &Painter, center: Pos2, col: Color32) {
    p.add(Shape::convex_polygon(
        vec![
            Pos2::new(center.x - 2.0, center.y - 3.5),
            Pos2::new(center.x + 2.5, center.y),
            Pos2::new(center.x - 2.0, center.y + 3.5),
        ],
        col,
        Stroke::NONE,
    ));
}

/// Magnifying glass icon (`AddSourceMagnifyingGlass.svg`)
pub fn paint_search_icon(p: &Painter, center: Pos2, col: Color32) {
    let s = Stroke::new(1.3_f32, col);
    let c = Pos2::new(center.x - 1.5, center.y - 1.5);
    p.circle_stroke(c, 4.2, s);
    p.line_segment(
        [Pos2::new(c.x + 3.0, c.y + 3.0), Pos2::new(center.x + 5.5, center.y + 5.5)],
        s,
    );
}

/// Vertical 3-dot more menu icon (`misc-dots.svg`)
pub fn paint_more_dots(p: &Painter, center: Pos2, col: Color32) {
    for dy in [-4.5_f32, 0.0, 4.5] {
        p.circle_filled(Pos2::new(center.x, center.y + dy), 1.3, col);
    }
}

/// 5-point star icon (Favorites & right side of Add Shot rows)
pub fn paint_star_icon(p: &Painter, center: Pos2, radius: f32, filled: bool, col: Color32) {
    let mut pts = Vec::with_capacity(11);
    for i in 0..10 {
        let r = if i % 2 == 0 { radius } else { radius * 0.44 };
        let ang = -PI * 0.5 + (i as f32) * PI / 5.0;
        pts.push(Pos2::new(center.x + ang.cos() * r, center.y + ang.sin() * r));
    }
    if filled {
        // Fill star with 5 triangles from center so concave shape renders cleanly
        for i in 0..10 {
            let a = pts[i];
            let b = pts[(i + 1) % 10];
            p.add(Shape::convex_polygon(vec![center, a, b], col, Stroke::NONE));
        }
    } else {
        pts.push(pts[0]);
        p.add(Shape::line(pts, Stroke::new(1.1_f32, col)));
    }
}

/// Crisp vector icons for all 11 Wirecast `Add Shot` sidebar categories (matching Screenshot 1 & 4)
pub fn paint_category_icon(p: &Painter, c: Pos2, category: &str, col: Color32) {
    let s = Stroke::new(1.2_f32, col);
    match category {
        "All" => {
            // 3x3 grid icon
            let r = Rect::from_center_size(c, Vec2::splat(11.0));
            p.rect_stroke(r, 0.5, s, StrokeKind::Inside);
            for t in [1.0 / 3.0, 2.0 / 3.0] {
                let x = r.left() + r.width() * t;
                let y = r.top() + r.height() * t;
                p.line_segment([Pos2::new(x, r.top()), Pos2::new(x, r.bottom())], s);
                p.line_segment([Pos2::new(r.left(), y), Pos2::new(r.right(), y)], s);
            }
        }
        "Favorites" => {
            paint_star_icon(p, c, 6.2, false, col);
        }
        "Video Capture" => {
            // Camcorder outline
            let body = Rect::from_center_size(Pos2::new(c.x - 1.8, c.y), Vec2::new(8.5, 6.8));
            p.rect_stroke(body, 1.0, s, StrokeKind::Inside);
            p.add(Shape::line(
                vec![
                    Pos2::new(body.right(), c.y - 1.5),
                    Pos2::new(c.x + 6.2, c.y - 3.5),
                    Pos2::new(c.x + 6.2, c.y + 3.5),
                    Pos2::new(body.right(), c.y + 1.5),
                ],
                s,
            ));
        }
        "Audio Capture" => {
            paint_tab_audio(p, c, col);
        }
        "Media Files" => {
            // Film / play frame
            let r = Rect::from_center_size(c, Vec2::new(12.0, 9.0));
            p.rect_stroke(r, 1.0, s, StrokeKind::Inside);
            p.add(Shape::convex_polygon(
                vec![
                    Pos2::new(c.x - 1.8, c.y - 2.6),
                    Pos2::new(c.x + 3.0, c.y),
                    Pos2::new(c.x - 1.8, c.y + 2.6),
                ],
                col,
                Stroke::NONE,
            ));
        }
        "Network" => {
            // Connected nodes icon
            let a = Rect::from_center_size(Pos2::new(c.x - 4.0, c.y), Vec2::splat(4.0));
            let b = Rect::from_center_size(Pos2::new(c.x + 3.5, c.y - 3.8), Vec2::splat(3.6));
            let d = Rect::from_center_size(Pos2::new(c.x + 3.5, c.y + 3.8), Vec2::splat(3.6));
            p.rect_stroke(a, 0.5, s, StrokeKind::Inside);
            p.rect_stroke(b, 0.5, s, StrokeKind::Inside);
            p.rect_stroke(d, 0.5, s, StrokeKind::Inside);
            p.line_segment([Pos2::new(a.right(), c.y), Pos2::new(b.left(), b.center().y)], s);
            p.line_segment([Pos2::new(a.right(), c.y), Pos2::new(d.left(), d.center().y)], s);
        }
        "Screen Capture" => {
            paint_monitor_icon(p, c, 12.0, col);
        }
        "Overlays" => {
            // Overlapping circle & square
            let sq = Rect::from_center_size(Pos2::new(c.x - 1.5, c.y + 1.5), Vec2::splat(7.5));
            p.rect_stroke(sq, 0.8, s, StrokeKind::Inside);
            p.circle_stroke(Pos2::new(c.x + 2.5, c.y - 2.2), 3.6, s);
        }
        "Backgrounds" => {
            paint_tab_layers(p, c, col);
        }
        "Templates" => {
            // Split layout grid
            let r = Rect::from_center_size(c, Vec2::new(11.5, 9.0));
            p.rect_stroke(r, 0.8, s, StrokeKind::Inside);
            p.line_segment([Pos2::new(c.x - 1.0, r.top()), Pos2::new(c.x - 1.0, r.bottom())], s);
            p.line_segment([Pos2::new(c.x - 1.0, c.y), Pos2::new(r.right(), c.y)], s);
        }
        _ => {
            // Shots clapperboard
            let r = Rect::from_center_size(Pos2::new(c.x, c.y + 1.2), Vec2::new(11.0, 7.6));
            p.rect_stroke(r, 0.8, s, StrokeKind::Inside);
            p.line_segment([Pos2::new(r.left(), r.top() - 2.5), Pos2::new(r.right(), r.top() - 2.5)], s);
            p.line_segment([Pos2::new(r.left() + 3.0, r.top() - 2.5), Pos2::new(r.left() + 1.0, r.top())], s);
            p.line_segment([Pos2::new(r.left() + 7.5, r.top() - 2.5), Pos2::new(r.left() + 5.5, r.top())], s);
        }
    }
}
