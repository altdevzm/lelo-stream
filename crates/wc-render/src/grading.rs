use crate::effects::Lut3DTable;
use std::io::{Result, Write};
use std::path::Path;
use wc_core::{ColorGradeConfig, ColorSpaceTransfer, CurvePoint, PowerWindowShape};

/// Build a 256-entry 1D lookup table from sorted control points for O(1) per-pixel curve evaluation
fn bake_curve_lut(points: &[CurvePoint]) -> [f32; 256] {
    let mut sorted = points.to_vec();
    sorted.sort_by(|a, b| a.x.total_cmp(&b.x));
    let mut lut = [0.0_f32; 256];
    for i in 0..256 {
        let x = i as f32 / 255.0;
        lut[i] = eval_piecewise_smooth(&sorted, x).clamp(0.0, 1.0);
    }
    lut
}

fn eval_piecewise_smooth(pts: &[CurvePoint], x: f32) -> f32 {
    if pts.is_empty() {
        return x;
    }
    if x <= pts[0].x {
        return pts[0].y;
    }
    let last = pts.last().unwrap();
    if x >= last.x {
        return last.y;
    }
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        if x >= a.x && x <= b.x {
            let t = ((x - a.x) / (b.x - a.x).max(1e-5)).clamp(0.0, 1.0);
            // Smoothstep Hermite blend between segments for clean S-curves
            let s = t * t * (3.0 - 2.0 * t);
            return a.y + (b.y - a.y) * (0.35 * s + 0.65 * t);
        }
    }
    last.y
}

#[inline]
fn rgb_to_hsl(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = 0.5 * (max + min);
    let d = max - min;
    if d < 1e-5 {
        return (0.0, 0.0, l);
    }
    let s = if l > 0.5 {
        d / (2.0 - max - min).max(1e-5)
    } else {
        d / (max + min).max(1e-5)
    };
    let mut h = if (max - r).abs() < 1e-6 {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if (max - g).abs() < 1e-6 {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    h *= 60.0;
    (h % 360.0, s.clamp(0.0, 1.0), l.clamp(0.0, 1.0))
}

#[inline]
fn hsl_to_rgb(h_deg: f32, s: f32, l: f32) -> (f32, f32, f32) {
    if s <= 1e-5 {
        return (l, l, l);
    }
    let h = ((h_deg % 360.0) + 360.0) % 360.0 / 360.0;
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let hue2rgb = |mut t: f32| {
        if t < 0.0 {
            t += 1.0;
        }
        if t > 1.0 {
            t -= 1.0;
        }
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    (hue2rgb(h + 1.0 / 3.0), hue2rgb(h), hue2rgb(h - 1.0 / 3.0))
}

#[inline]
fn sample_hue_6(table: &[f32; 6], hue_deg: f32) -> f32 {
    let h = ((hue_deg % 360.0) + 360.0) % 360.0 / 60.0;
    let i0 = (h.floor() as usize) % 6;
    let i1 = (i0 + 1) % 6;
    let f = h - h.floor();
    table[i0] + (table[i1] - table[i0]) * f
}

/// Evaluate a single RGB pixel `[0..1]` through the full primary + wheel + curve + LUT grading pipeline.
#[allow(clippy::too_many_arguments)]
#[inline]
pub fn grade_rgb_pixel(
    mut r: f32,
    mut g: f32,
    mut b: f32,
    grade: &ColorGradeConfig,
    master_lut: &[f32; 256],
    red_lut: &[f32; 256],
    green_lut: &[f32; 256],
    blue_lut: &[f32; 256],
    tech_lut: Option<&Lut3DTable>,
    creative_lut: Option<&Lut3DTable>,
    use_hue_curves: bool,
) -> (f32, f32, f32) {
    // 1. Input Colour Space Transfer (Log -> Rec.709 S-curve) + Technical Conversion LUT
    if grade.input_space == ColorSpaceTransfer::LogToRec709 {
        let log_to_709 = |v: f32| {
            let c = ((v - 0.092) / 0.85).clamp(0.0, 1.0);
            c * c * (3.0 - 2.0 * c)
        };
        r = log_to_709(r);
        g = log_to_709(g);
        b = log_to_709(b);
    }
    if let Some(tlut) = tech_lut {
        let (tr, tg, tb) = tlut.sample(r, g, b);
        let k = grade.tech_lut_intensity.clamp(0.0, 1.0);
        r = r + (tr - r) * k;
        g = g + (tg - g) * k;
        b = b + (tb - b) * k;
    }

    // 2. Exposure (stops: 2^EV) & White Balance (Temp / Tint)
    let exp_mult = 2.0_f32.powf(grade.exposure_ev.clamp(-4.0, 4.0));
    r *= exp_mult * (1.0 + grade.temperature * 0.22);
    g *= exp_mult * (1.0 - grade.tint * 0.16);
    b *= exp_mult * (1.0 - grade.temperature * 0.22);

    // 3. 4 Professional Colour Wheels (Lift / Shadows, Gamma / Midtones, Gain / Highlights, Offset / Global)
    let lift = grade.lift.rgb_offset(0.35);
    let gamma = grade.gamma.rgb_offset(0.45);
    let gain = grade.gain.rgb_offset(0.50);
    let offset = grade.offset.rgb_offset(0.30);

    let apply_wheel = |v: f32, li: f32, ga: f32, gn: f32, of: f32| -> f32 {
        let mut x = v * (1.0 + gn) + li * (1.0 - v.clamp(0.0, 1.0)) + of;
        x = x.clamp(0.0, 2.0);
        if ga.abs() > 1e-4 {
            let p = 2.0_f32.powf(-ga);
            x = x.max(0.0).powf(p);
        }
        x
    };
    r = apply_wheel(r, lift[0], gamma[0], gain[0], offset[0]);
    g = apply_wheel(g, lift[1], gamma[1], gain[1], offset[1]);
    b = apply_wheel(b, lift[2], gamma[2], gain[2], offset[2]);

    // 4. Brightness, Contrast (pivot 0.5) & Tonal Zones (Shadows / Highlights / Blacks / Whites)
    let br = grade.brightness;
    let ct = grade.contrast.clamp(0.1, 3.0);
    r = (r - 0.5) * ct + 0.5 + br;
    g = (g - 0.5) * ct + 0.5 + br;
    b = (b - 0.5) * ct + 0.5 + br;

    let luma = (0.2126 * r + 0.7152 * g + 0.0722 * b).clamp(0.0, 1.0);
    let sh_w = (1.0 - luma).powi(2);
    let hi_w = luma * luma;
    let blk_w = (1.0 - luma).powi(4);
    let wht_w = luma.powi(4);
    let tone_delta = grade.shadows * 0.28 * sh_w
        + grade.highlights * 0.28 * hi_w
        + grade.blacks * 0.22 * blk_w
        + grade.whites * 0.22 * wht_w;
    r = (r + tone_delta).clamp(0.0, 1.0);
    g = (g + tone_delta).clamp(0.0, 1.0);
    b = (b + tone_delta).clamp(0.0, 1.0);

    // 5. Master + RGB Curves (O(1) baked 256-LUT lookup)
    r = master_lut[(red_lut[(r * 255.0) as usize].clamp(0.0, 1.0) * 255.0) as usize];
    g = master_lut[(green_lut[(g * 255.0) as usize].clamp(0.0, 1.0) * 255.0) as usize];
    b = master_lut[(blue_lut[(b * 255.0) as usize].clamp(0.0, 1.0) * 255.0) as usize];

    // 6. Saturation & Vibrance (vibrance protects already-saturated skin tones)
    let y_luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let max_c = r.max(g).max(b);
    let min_c = r.min(g).min(b);
    let cur_sat = max_c - min_c;
    let vib_boost = grade.vibrance * (1.0 - cur_sat).clamp(0.0, 1.0) * 0.65;
    let sat = (grade.saturation + vib_boost).clamp(0.0, 3.0);
    r = (y_luma + (r - y_luma) * sat).clamp(0.0, 1.0);
    g = (y_luma + (g - y_luma) * sat).clamp(0.0, 1.0);
    b = (y_luma + (b - y_luma) * sat).clamp(0.0, 1.0);

    // 7. Hue-vs-Sat / Hue-vs-Hue / Hue-vs-Lum / Lum-vs-Sat Curves (only computed if modified)
    if use_hue_curves {
        let (mut h, mut s, mut l) = rgb_to_hsl(r, g, b);
        let h_sat = sample_hue_6(&grade.curves.hue_vs_sat, h);
        let h_hue = sample_hue_6(&grade.curves.hue_vs_hue, h);
        let h_lum = sample_hue_6(&grade.curves.hue_vs_lum, h);
        let l_sat = if l < 0.5 {
            let t = l * 2.0;
            grade.curves.lum_vs_sat[0] + (grade.curves.lum_vs_sat[1] - grade.curves.lum_vs_sat[0]) * t
        } else {
            let t = (l - 0.5) * 2.0;
            grade.curves.lum_vs_sat[1] + (grade.curves.lum_vs_sat[2] - grade.curves.lum_vs_sat[1]) * t
        };
        h = (h + h_hue + 360.0) % 360.0;
        s = (s * h_sat * l_sat).clamp(0.0, 1.0);
        l = (l + h_lum * 0.35).clamp(0.0, 1.0);
        let (nr, ng, nb) = hsl_to_rgb(h, s, l);
        r = nr;
        g = ng;
        b = nb;
    }

    // 8. Creative Look 3D .cube LUT
    if let Some(clut) = creative_lut {
        let (cr, cg, cb) = clut.sample(r, g, b);
        let k = grade.creative_lut_intensity.clamp(0.0, 1.0);
        r = r + (cr - r) * k;
        g = g + (cg - g) * k;
        b = b + (cb - b) * k;
    }

    (r.clamp(0.0, 1.0), g.clamp(0.0, 1.0), b.clamp(0.0, 1.0))
}

/// Apply the complete Colour Grade (Primary, 4 Wheels, Curves, LUTs, Secondary HSL Qualifier,
/// Power Window Mask, and optional Before/After Split-Screen Wipe) directly to an RGBA frame in-place.
pub fn apply_color_grade_rgba(
    rgba: &mut [u8],
    width: u32,
    height: u32,
    grade: &ColorGradeConfig,
    tech_lut: Option<&Lut3DTable>,
    creative_lut: Option<&Lut3DTable>,
) {
    if !grade.is_active_non_identity() || width == 0 || height == 0 {
        return;
    }

    let master_lut = bake_curve_lut(&grade.curves.master);
    let red_lut = bake_curve_lut(&grade.curves.red);
    let green_lut = bake_curve_lut(&grade.curves.green);
    let blue_lut = bake_curve_lut(&grade.curves.blue);
    let use_hue_curves = grade.curves.hue_vs_sat.iter().any(|&v| (v - 1.0).abs() > 1e-3)
        || grade.curves.hue_vs_hue.iter().any(|&v| v.abs() > 1e-3)
        || grade.curves.hue_vs_lum.iter().any(|&v| v.abs() > 1e-3)
        || grade.curves.lum_vs_sat.iter().any(|&v| (v - 1.0).abs() > 1e-3);

    let split_x = if grade.split_screen_enabled {
        (grade.split_screen_pos.clamp(0.0, 1.0) * width as f32) as u32
    } else {
        0
    };
    let inv_w = 1.0 / width as f32;
    let inv_h = 1.0 / height as f32;
    let q = &grade.qualifier;
    let pw = &grade.power_window;

    for y in 0..height {
        let ny = (y as f32 + 0.5) * inv_h;
        let row_off = (y * width * 4) as usize;
        for x in 0..width {
            let idx = row_off + (x * 4) as usize;
            if idx + 3 >= rgba.len() {
                break;
            }
            if grade.split_screen_enabled {
                if x + 1 == split_x || x == split_x {
                    // Crisp 2px Wirecast Gold split-screen divider
                    rgba[idx] = 223;
                    rgba[idx + 1] = 155;
                    rgba[idx + 2] = 8;
                    continue;
                }
                if x < split_x {
                    continue; // Left side shows ungraded Original
                }
            }

            let orig_r = rgba[idx] as f32 / 255.0;
            let orig_g = rgba[idx + 1] as f32 / 255.0;
            let orig_b = rgba[idx + 2] as f32 / 255.0;

            let (mut r, mut g, mut b) = grade_rgb_pixel(
                orig_r,
                orig_g,
                orig_b,
                grade,
                &master_lut,
                &red_lut,
                &green_lut,
                &blue_lut,
                tech_lut,
                creative_lut,
                use_hue_curves,
            );

            // Secondary Grading: HSL Qualifier &/or Power Window Mask
            if q.enabled || pw.enabled {
                let mut mask = 1.0_f32;
                if q.enabled {
                    let (h, s, l) = rgb_to_hsl(r, g, b);
                    let soft = q.softness.max(0.01);
                    let mut dh = (h - q.hue_center_deg).abs();
                    if dh > 180.0 {
                        dh = 360.0 - dh;
                    }
                    let half_w = (q.hue_width_deg * 0.5).max(2.0);
                    let h_m = (1.0 - ((dh - half_w) / (soft * 90.0)).clamp(0.0, 1.0)).clamp(0.0, 1.0);
                    let range_mask = |v: f32, lo: f32, hi: f32, soft: f32| -> f32 {
                        if v < lo {
                            (1.0 - (lo - v) / soft).clamp(0.0, 1.0)
                        } else if v > hi {
                            (1.0 - (v - hi) / soft).clamp(0.0, 1.0)
                        } else {
                            1.0
                        }
                    };
                    let s_m = range_mask(s, q.sat_min, q.sat_max, soft);
                    let l_m = range_mask(l, q.luma_min, q.luma_max, soft);
                    let mut qm = (h_m * s_m * l_m).clamp(0.0, 1.0);
                    if q.invert {
                        qm = 1.0 - qm;
                    }
                    mask *= qm;
                }
                if pw.enabled {
                    let nx = (x as f32 + 0.5) * inv_w;
                    let dx = (nx - pw.center_x) / pw.radius_x.max(0.02);
                    let dy = (ny - pw.center_y) / pw.radius_y.max(0.02);
                    let dist = match pw.shape {
                        PowerWindowShape::Circle => (dx * dx + dy * dy).sqrt(),
                        PowerWindowShape::Rectangle => dx.abs().max(dy.abs()),
                    };
                    let f = pw.feather.max(0.01);
                    let mut pm = (1.0 - ((dist - 1.0) / f).clamp(0.0, 1.0)).clamp(0.0, 1.0);
                    if pw.invert {
                        pm = 1.0 - pm;
                    }
                    mask *= pm;
                }

                if q.enabled && q.highlight_matte {
                    // Show qualified pixels in color against dark grayscale background
                    let gray = (0.2126 * r + 0.7152 * g + 0.0722 * b) * 0.25;
                    r = gray + (r - gray) * mask;
                    g = gray + (g - gray) * mask;
                    b = gray + (b - gray) * mask;
                } else if mask > 1e-3 {
                    let sec_exp = 2.0_f32.powf(q.sec_exposure_ev.clamp(-3.0, 3.0));
                    let mut sr = (r * sec_exp * (1.0 + q.sec_temperature * 0.2)).clamp(0.0, 1.0);
                    let mut sg = (g * sec_exp).clamp(0.0, 1.0);
                    let mut sb = (b * sec_exp * (1.0 - q.sec_temperature * 0.2)).clamp(0.0, 1.0);
                    if q.sec_hue_shift_deg.abs() > 0.1 || (q.sec_saturation - 1.0).abs() > 0.01 {
                        let (sh, ss, sl) = rgb_to_hsl(sr, sg, sb);
                        let (nr, ng, nb) = hsl_to_rgb(
                            (sh + q.sec_hue_shift_deg + 360.0) % 360.0,
                            (ss * q.sec_saturation).clamp(0.0, 1.0),
                            sl,
                        );
                        sr = nr;
                        sg = ng;
                        sb = nb;
                    }
                    r = r + (sr - r) * mask;
                    g = g + (sg - g) * mask;
                    b = b + (sb - b) * mask;
                }
            }

            rgba[idx] = (r.clamp(0.0, 1.0) * 255.0).round() as u8;
            rgba[idx + 1] = (g.clamp(0.0, 1.0) * 255.0).round() as u8;
            rgba[idx + 2] = (b.clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }
}

/// Export the active primary + wheel + curve grade to an industry-standard Adobe `.cube` 3D LUT file.
pub fn export_grade_to_cube_lut(grade: &ColorGradeConfig, size: usize, path: &Path) -> Result<()> {
    let n = size.clamp(9, 33);
    let master_lut = bake_curve_lut(&grade.curves.master);
    let red_lut = bake_curve_lut(&grade.curves.red);
    let green_lut = bake_curve_lut(&grade.curves.green);
    let blue_lut = bake_curve_lut(&grade.curves.blue);
    let use_hue_curves = grade.curves.hue_vs_sat.iter().any(|&v| (v - 1.0).abs() > 1e-3)
        || grade.curves.hue_vs_hue.iter().any(|&v| v.abs() > 1e-3)
        || grade.curves.hue_vs_lum.iter().any(|&v| v.abs() > 1e-3)
        || grade.curves.lum_vs_sat.iter().any(|&v| (v - 1.0).abs() > 1e-3);

    let mut file = std::fs::File::create(path)?;
    writeln!(file, "TITLE \"Lelo Stream Exported Grade\"")?;
    writeln!(file, "LUT_3D_SIZE {n}")?;
    writeln!(file, "DOMAIN_MIN 0.0 0.0 0.0")?;
    writeln!(file, "DOMAIN_MAX 1.0 1.0 1.0")?;

    let denom = (n - 1) as f32;
    for bi in 0..n {
        let b = bi as f32 / denom;
        for gi in 0..n {
            let g = gi as f32 / denom;
            for ri in 0..n {
                let r = ri as f32 / denom;
                let (or, og, ob) = grade_rgb_pixel(
                    r,
                    g,
                    b,
                    grade,
                    &master_lut,
                    &red_lut,
                    &green_lut,
                    &blue_lut,
                    None,
                    None,
                    use_hue_curves,
                );
                writeln!(file, "{or:.6} {og:.6} {ob:.6}")?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exposure_lift_gamma_gain_and_hsl_qualifier_are_pixel_exact() {
        // 1. +1 EV exposure must double a mid-dark gray pixel (64 -> ~128)
        let mut grade = ColorGradeConfig::default();
        grade.enabled = true;
        grade.exposure_ev = 1.0;
        let mut px = vec![64u8, 64, 64, 255];
        apply_color_grade_rgba(&mut px, 1, 1, &grade, None, None);
        assert!(
            (px[0] as i32 - 128).abs() <= 2,
            "expected +1 EV to double 64 -> ~128, got {}",
            px[0]
        );

        // 2. Split-screen wipe must keep left half ungraded and grade right half
        let mut split_grade = ColorGradeConfig::default();
        split_grade.enabled = true;
        split_grade.exposure_ev = 1.0;
        split_grade.split_screen_enabled = true;
        split_grade.split_screen_pos = 0.5;
        let mut frame = vec![64u8; 8 * 1 * 4];
        for p in frame.chunks_exact_mut(4) {
            p[3] = 255;
        }
        apply_color_grade_rgba(&mut frame, 8, 1, &split_grade, None, None);
        assert_eq!(frame[0], 64, "left side of split-screen must remain original");
        assert!(
            (frame[7 * 4] as i32 - 128).abs() <= 2,
            "right side of split-screen must be graded"
        );

        // 3. HSL Qualifier isolating Red must desaturate Red while leaving Blue untouched
        let mut sec_grade = ColorGradeConfig::default();
        sec_grade.enabled = true;
        sec_grade.qualifier.enabled = true;
        sec_grade.qualifier.hue_center_deg = 0.0;
        sec_grade.qualifier.hue_width_deg = 40.0;
        sec_grade.qualifier.sec_saturation = 0.0;
        let mut two_px = vec![
            220u8, 30, 30, 255, // Red pixel (qualified)
            30u8, 30, 220, 255, // Blue pixel (not qualified)
        ];
        apply_color_grade_rgba(&mut two_px, 2, 1, &sec_grade, None, None);
        assert!(
            (two_px[0] as i32 - two_px[1] as i32).abs() < 12,
            "qualified red pixel should be desaturated: {:?}",
            &two_px[0..3]
        );
        assert!(
            two_px[6] > 200 && two_px[4] < 50,
            "unqualified blue pixel must remain blue: {:?}",
            &two_px[4..7]
        );
    }

    #[test]
    fn export_and_reload_cube_lut_roundtrips_grade() {
        let mut grade = ColorGradeConfig::default();
        grade.enabled = true;
        grade.temperature = 0.4;
        grade.contrast = 1.25;
        grade.saturation = 1.2;

        let path = std::env::temp_dir().join(format!("wc_grade_export_{}.cube", uuid::Uuid::new_v4()));
        export_grade_to_cube_lut(&grade, 17, &path).expect("export cube lut");
        let txt = std::fs::read_to_string(&path).expect("read exported cube lut");
        let reloaded = Lut3DTable::from_cube_str(&txt).expect("reload exported cube lut");
        let (r, g, b) = reloaded.sample(0.5, 0.5, 0.5);
        assert!(r > b, "warm exported LUT should boost red over blue: ({r:.3}, {g:.3}, {b:.3})");
        let _ = std::fs::remove_file(&path);
    }
}
