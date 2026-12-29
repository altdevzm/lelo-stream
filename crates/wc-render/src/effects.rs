use std::collections::HashMap;
use std::sync::{Arc, OnceLock, RwLock};
use wc_core::{
    ChromaDisplayMode, ChromaKeyConfig, ColorCorrection, LumaKeyConfig, MatteShape, VideoFilter,
};

/// Real `.cube` 3D LUT color grading table with trilinear interpolation
#[derive(Debug, Clone)]
pub struct Lut3DTable {
    pub size: usize,
    pub data: Vec<[f32; 3]>,
}

impl Lut3DTable {
    pub fn from_cube_str(text: &str) -> Option<Self> {
        let mut size = 0usize;
        let mut data = Vec::new();
        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with("TITLE") || line.starts_with("DOMAIN_") {
                continue;
            }
            if let Some(rest) = line.strip_prefix("LUT_3D_SIZE") {
                size = rest.trim().parse::<usize>().ok()?;
                data.reserve(size * size * size);
                continue;
            }
            let mut parts = line.split_whitespace();
            if let (Some(rs), Some(gs), Some(bs)) = (parts.next(), parts.next(), parts.next()) {
                if let (Ok(r), Ok(g), Ok(b)) = (rs.parse::<f32>(), gs.parse::<f32>(), bs.parse::<f32>()) {
                    data.push([r.clamp(0.0, 1.0), g.clamp(0.0, 1.0), b.clamp(0.0, 1.0)]);
                }
            }
        }
        if size >= 2 && data.len() >= size * size * size {
            Some(Self { size, data })
        } else {
            None
        }
    }

    #[inline]
    pub fn sample(&self, r: f32, g: f32, b: f32) -> (f32, f32, f32) {
        let n = self.size;
        let max_i = (n - 1) as f32;
        let rf = r.clamp(0.0, 1.0) * max_i;
        let gf = g.clamp(0.0, 1.0) * max_i;
        let bf = b.clamp(0.0, 1.0) * max_i;

        let r0 = (rf.floor() as usize).min(n - 1);
        let g0 = (gf.floor() as usize).min(n - 1);
        let b0 = (bf.floor() as usize).min(n - 1);
        let r1 = (r0 + 1).min(n - 1);
        let g1 = (g0 + 1).min(n - 1);
        let b1 = (b0 + 1).min(n - 1);

        let dr = rf - r0 as f32;
        let dg = gf - g0 as f32;
        let db = bf - b0 as f32;

        let at = |ri: usize, gi: usize, bi: usize| self.data[(bi * n + gi) * n + ri];
        let c000 = at(r0, g0, b0);
        let c100 = at(r1, g0, b0);
        let c010 = at(r0, g1, b0);
        let c110 = at(r1, g1, b0);
        let c001 = at(r0, g0, b1);
        let c101 = at(r1, g0, b1);
        let c011 = at(r0, g1, b1);
        let c111 = at(r1, g1, b1);

        let mut out = [0.0_f32; 3];
        for ch in 0..3 {
            let c00 = c000[ch] * (1.0 - dr) + c100[ch] * dr;
            let c10 = c010[ch] * (1.0 - dr) + c110[ch] * dr;
            let c01 = c001[ch] * (1.0 - dr) + c101[ch] * dr;
            let c11 = c011[ch] * (1.0 - dr) + c111[ch] * dr;
            let c0 = c00 * (1.0 - dg) + c10 * dg;
            let c1 = c01 * (1.0 - dg) + c11 * dg;
            out[ch] = (c0 * (1.0 - db) + c1 * db).clamp(0.0, 1.0);
        }
        (out[0], out[1], out[2])
    }
}

static LUT_CACHE: OnceLock<RwLock<HashMap<String, Option<Arc<Lut3DTable>>>>> = OnceLock::new();

pub fn load_cached_lut(path: &str) -> Option<Arc<Lut3DTable>> {
    if path.is_empty() {
        return None;
    }
    let cache = LUT_CACHE.get_or_init(|| RwLock::new(HashMap::new()));
    if let Ok(guard) = cache.read() {
        if let Some(entry) = guard.get(path) {
            return entry.clone();
        }
    }
    let parsed = std::fs::read_to_string(path)
        .ok()
        .and_then(|s| Lut3DTable::from_cube_str(&s))
        .map(Arc::new);
    if let Ok(mut guard) = cache.write() {
        guard.insert(path.to_string(), parsed.clone());
    }
    parsed
}

#[inline]
pub fn apply_color_correction(r: f32, g: f32, b: f32, cc: &ColorCorrection) -> (f32, f32, f32) {
    let mut rr = (r - 0.5) * cc.contrast + 0.5 + cc.brightness;
    let mut gg = (g - 0.5) * cc.contrast + 0.5 + cc.brightness;
    let mut bb = (b - 0.5) * cc.contrast + 0.5 + cc.brightness;

    if (cc.gamma - 1.0).abs() > 0.01 {
        let inv = 1.0 / cc.gamma.max(0.1);
        rr = rr.max(0.0).powf(inv);
        gg = gg.max(0.0).powf(inv);
        bb = bb.max(0.0).powf(inv);
    }

    if (cc.saturation - 1.0).abs() > 0.01 {
        let luma = 0.2126 * rr + 0.7152 * gg + 0.0722 * bb;
        rr = luma + (rr - luma) * cc.saturation;
        gg = luma + (gg - luma) * cc.saturation;
        bb = luma + (bb - luma) * cc.saturation;
    }

    if cc.hue_shift.abs() > 0.5 {
        let rad = cc.hue_shift.to_radians();
        let cos_a = rad.cos();
        let sin_a = rad.sin();
        let nr = rr * (0.299 + 0.701 * cos_a + 0.168 * sin_a)
            + gg * (0.587 - 0.587 * cos_a + 0.330 * sin_a)
            + bb * (0.114 - 0.114 * cos_a - 0.497 * sin_a);
        let ng = rr * (0.299 - 0.299 * cos_a - 0.328 * sin_a)
            + gg * (0.587 + 0.413 * cos_a + 0.035 * sin_a)
            + bb * (0.114 - 0.114 * cos_a + 0.292 * sin_a);
        let nb = rr * (0.299 - 0.300 * cos_a + 1.250 * sin_a)
            + gg * (0.587 - 0.588 * cos_a - 1.050 * sin_a)
            + bb * (0.114 + 0.886 * cos_a - 0.203 * sin_a);
        rr = nr;
        gg = ng;
        bb = nb;
    }

    (
        rr.clamp(0.0, 1.0),
        gg.clamp(0.0, 1.0),
        bb.clamp(0.0, 1.0),
    )
}

/// Wirecast-style Chroma Key in Cb/Cr chromaticity space with spill suppression, solidify & alpha clip
#[inline]
pub fn apply_chroma_key(
    mut r: f32,
    mut g: f32,
    mut b: f32,
    mut a: f32,
    ck: &ChromaKeyConfig,
) -> (f32, f32, f32, f32) {
    if !ck.enabled {
        return (r, g, b, a);
    }
    let kr = ck.key_color[0] as f32 / 255.0;
    let kg = ck.key_color[1] as f32 / 255.0;
    let kb = ck.key_color[2] as f32 / 255.0;

    let (cb, cr) = rgb_to_cbcr(r, g, b);
    let (kcb, kcr) = rgb_to_cbcr(kr, kg, kb);

    let dist = ((cb - kcb).powi(2) + (cr - kcr).powi(2)).sqrt();
    let thresh = (ck.threshold * 0.65).max(0.01);
    let soft = (0.06 + (1.0 - ck.solidify) * 0.14).max(0.01);
    let mut mask = ((dist - thresh * 0.6) / soft).clamp(0.0, 1.0);

    // Alpha clip min/max
    let amin = ck.alpha_clip_min as f32 / 255.0;
    let amax = (ck.alpha_clip_max as f32 / 255.0).max(amin + 0.01);
    mask = ((mask - amin) / (amax - amin)).clamp(0.0, 1.0);

    // Spill suppression (removes green/blue color cast on foreground edges)
    if ck.spill_suppression > 0.01 {
        if kg >= kr && kg >= kb {
            let max_rb = r.max(b);
            if g > max_rb {
                let excess = g - max_rb;
                g -= excess * ck.spill_suppression;
                r = (r + excess * ck.edge_coloring * 0.15).clamp(0.0, 1.0);
                b = (b + excess * ck.edge_coloring * 0.15).clamp(0.0, 1.0);
            }
        } else if kb >= kr && kb >= kg {
            let max_rg = r.max(g);
            if b > max_rg {
                b -= (b - max_rg) * ck.spill_suppression;
            }
        }
    }

    a *= mask;
    match ck.display_mode {
        ChromaDisplayMode::Result => (r, g, b, a),
        ChromaDisplayMode::AlphaWhite => (mask, mask, mask, 1.0),
        ChromaDisplayMode::AlphaBlack => (1.0 - mask, 1.0 - mask, 1.0 - mask, 1.0),
    }
}

#[inline]
pub fn apply_luma_key(r: f32, g: f32, b: f32, a: f32, lk: &LumaKeyConfig) -> (f32, f32, f32, f32) {
    if !lk.enabled {
        return (r, g, b, a);
    }
    let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let soft = lk.softness.max(0.005);
    let mut mask = if luma >= lk.min_luma && luma <= lk.max_luma {
        0.0
    } else if luma < lk.min_luma {
        ((lk.min_luma - luma) / soft).clamp(0.0, 1.0)
    } else {
        ((luma - lk.max_luma) / soft).clamp(0.0, 1.0)
    };
    if lk.invert {
        mask = 1.0 - mask;
    }
    (r, g, b, a * mask)
}

#[inline]
pub fn apply_pixel_filters(
    mut r: f32,
    mut g: f32,
    mut b: f32,
    mut a: f32,
    u: f32,
    v: f32,
    filters: &[VideoFilter],
) -> (f32, f32, f32, f32) {
    for f in filters {
        match f {
            VideoFilter::ChromaKey(ck) => {
                (r, g, b, a) = apply_chroma_key(r, g, b, a, ck);
            }
            VideoFilter::LumaKey(lk) => {
                (r, g, b, a) = apply_luma_key(r, g, b, a, lk);
            }
            VideoFilter::Grayscale { enabled, amount } if *enabled => {
                let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
                r = r * (1.0 - amount) + luma * amount;
                g = g * (1.0 - amount) + luma * amount;
                b = b * (1.0 - amount) + luma * amount;
            }
            VideoFilter::Sepia { enabled, amount } if *enabled => {
                let sr = (0.393 * r + 0.769 * g + 0.189 * b).min(1.0);
                let sg = (0.349 * r + 0.686 * g + 0.168 * b).min(1.0);
                let sb = (0.272 * r + 0.534 * g + 0.131 * b).min(1.0);
                r = r * (1.0 - amount) + sr * amount;
                g = g * (1.0 - amount) + sg * amount;
                b = b * (1.0 - amount) + sb * amount;
            }
            VideoFilter::Invert { enabled } if *enabled => {
                r = 1.0 - r;
                g = 1.0 - g;
                b = 1.0 - b;
            }
            VideoFilter::Vignette { enabled, strength } if *enabled => {
                let dx = u - 0.5;
                let dy = v - 0.5;
                let dist = (dx * dx + dy * dy).sqrt() * 2.0;
                let factor = (1.0 - dist * dist * (*strength) * 0.75).clamp(0.0, 1.0);
                r *= factor;
                g *= factor;
                b *= factor;
            }
            VideoFilter::Lut3D { enabled, path, intensity } if *enabled => {
                if let Some(lut) = load_cached_lut(path) {
                    let (lr, lg, lb) = lut.sample(r, g, b);
                    let w = intensity.clamp(0.0, 1.0);
                    r = r * (1.0 - w) + lr * w;
                    g = g * (1.0 - w) + lg * w;
                    b = b * (1.0 - w) + lb * w;
                }
            }
            _ => {}
        }
    }
    (r, g, b, a)
}

/// Evaluate Wirecast's 10 built-in shape mattes + corner radius + edge feathering in UV space [0..1]
#[inline]
pub fn evaluate_matte_alpha(
    u: f32,
    v: f32,
    matte: MatteShape,
    corner_radius: f32,
    feather: f32,
) -> f32 {
    let mut alpha = 1.0_f32;
    let cx = (u - 0.5) * 2.0;
    let cy = (v - 0.5) * 2.0;

    match matte {
        MatteShape::None => {}
        MatteShape::Oval => {
            let d = (cx * cx + cy * cy).sqrt();
            alpha = ((1.0 - d) / 0.04).clamp(0.0, 1.0);
        }
        MatteShape::Rounded => {
            let r = 0.22;
            let qx = cx.abs() - (1.0 - r);
            let qy = cy.abs() - (1.0 - r);
            let d = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() - r;
            alpha = ((-d) / 0.03).clamp(0.0, 1.0);
        }
        MatteShape::Heart => {
            let x = cx * 1.15;
            let y = -cy * 1.15 - 0.1;
            let f = (x * x + y * y - 1.0).powi(3) - x * x * y * y * y;
            alpha = if f <= 0.0 { 1.0 } else { 0.0 };
        }
        MatteShape::Star => {
            let angle = cy.atan2(cx);
            let r = (cx * cx + cy * cy).sqrt();
            let star_r = 0.68 + 0.28 * (5.0 * angle).cos();
            alpha = ((star_r - r) / 0.04).clamp(0.0, 1.0);
        }
        MatteShape::Cloud | MatteShape::Rough | MatteShape::Wobbly | MatteShape::SawtoothBadge => {
            let angle = cy.atan2(cx);
            let r = (cx * cx + cy * cy).sqrt();
            let lobes = match matte {
                MatteShape::Cloud => 7.0,
                MatteShape::SawtoothBadge => 16.0,
                MatteShape::Rough => 24.0,
                _ => 10.0,
            };
            let amp = if matches!(matte, MatteShape::Cloud) {
                0.12
            } else {
                0.07
            };
            let bound = 0.85 + amp * (lobes * angle).sin();
            alpha = ((bound - r) / 0.04).clamp(0.0, 1.0);
        }
        MatteShape::SqueezeBox => {
            let bx = 1.0 - 0.18 * (cy * cy);
            let by = 1.0 - 0.18 * (cx * cx);
            alpha = if cx.abs() <= bx && cy.abs() <= by {
                1.0
            } else {
                0.0
            };
        }
        MatteShape::DropShadow => {
            let edge = u.min(1.0 - u).min(v).min(1.0 - v);
            alpha = (edge / 0.06).clamp(0.0, 1.0);
        }
    }

    if corner_radius > 0.005 {
        let r = corner_radius.clamp(0.0, 0.5);
        let qx = (u - 0.5).abs() - (0.5 - r);
        let qy = (v - 0.5).abs() - (0.5 - r);
        let d = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() - r;
        alpha = alpha.min(((-d) / 0.015).clamp(0.0, 1.0));
    }

    if feather > 0.005 {
        let edge = u.min(1.0 - u).min(v).min(1.0 - v);
        let f_alpha = (edge / feather.clamp(0.005, 0.45)).clamp(0.0, 1.0);
        alpha *= f_alpha;
    }

    alpha
}

#[inline]
fn rgb_to_cbcr(r: f32, g: f32, b: f32) -> (f32, f32) {
    let cb = -0.168736 * r - 0.331264 * g + 0.5 * b;
    let cr = 0.5 * r - 0.418688 * g - 0.081312 * b;
    (cb, cr)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chroma_key_removes_green_keeps_skin_tone() {
        let ck = ChromaKeyConfig::default();
        let (_, _, _, a_green) = apply_chroma_key(0.0, 0.72, 0.25, 1.0, &ck);
        let (_, _, _, a_fg) = apply_chroma_key(0.85, 0.62, 0.52, 1.0, &ck);
        assert!(a_green < 0.1, "green should be keyed out: {a_green}");
        assert!(a_fg > 0.9, "foreground skin tone should remain solid: {a_fg}");
    }

    #[test]
    fn lut3d_cube_parser_and_trilinear_eval_work() {
        // Minimal 2x2x2 channel-swap LUT (R <-> B)
        let cube = "\
TITLE \"SwapRB\"
LUT_3D_SIZE 2
0.0 0.0 0.0
0.0 0.0 1.0
0.0 1.0 0.0
0.0 1.0 1.0
1.0 0.0 0.0
1.0 0.0 1.0
1.0 1.0 0.0
1.0 1.0 1.0
";
        let lut = Lut3DTable::from_cube_str(cube).expect("valid 2x2x2 cube");
        let (r, g, b) = lut.sample(0.8, 0.4, 0.1);
        assert!((r - 0.1).abs() < 0.02);
        assert!((g - 0.4).abs() < 0.02);
        assert!((b - 0.8).abs() < 0.02);
    }
}
