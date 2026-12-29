use rayon::prelude::*;
use wc_core::TransitionKind;

/// Render any of Wirecast's 22 transitions between frame A (outgoing live) and frame B (incoming preview)
/// `t` progresses smoothly in [0.0, 1.0].
pub fn blend_transition(
    kind: TransitionKind,
    t_raw: f32,
    width: u32,
    height: u32,
    frame_a: &[u8],
    frame_b: &[u8],
    stinger_frame: Option<&[u8]>,
    stinger_cut_point: f32,
    out: &mut [u8],
) {
    let t = t_raw.clamp(0.0, 1.0);
    let w = width as usize;
    let h = height as usize;
    let row_bytes = w * 4;

    if matches!(kind, TransitionKind::Cut) || t >= 0.999 {
        out.copy_from_slice(frame_b);
        return;
    }
    if t <= 0.001 {
        out.copy_from_slice(frame_a);
        return;
    }

    // Smoothstep easing for cinematic broadcast feel
    let s = t * t * (3.0 - 2.0 * t);

    // Fast-path fixed-point integer crossfade for the default Smooth / Dissolve transitions
    if matches!(kind, TransitionKind::Smooth | TransitionKind::Dissolve) {
        let w_b = (s * 256.0).round().clamp(0.0, 256.0) as u32;
        let w_a = 256 - w_b;
        out.par_chunks_exact_mut(row_bytes)
            .enumerate()
            .with_min_len(48)
            .for_each(|(y, out_row)| {
                let off = y * row_bytes;
                let ra = &frame_a[off..off + row_bytes];
                let rb = &frame_b[off..off + row_bytes];
                for i in (0..row_bytes).step_by(4) {
                    out_row[i] = ((ra[i] as u32 * w_a + rb[i] as u32 * w_b) >> 8) as u8;
                    out_row[i + 1] = ((ra[i + 1] as u32 * w_a + rb[i + 1] as u32 * w_b) >> 8) as u8;
                    out_row[i + 2] = ((ra[i + 2] as u32 * w_a + rb[i + 2] as u32 * w_b) >> 8) as u8;
                    out_row[i + 3] = 255;
                }
            });
        return;
    }

    out.par_chunks_exact_mut(row_bytes)
        .enumerate()
        .with_min_len(48)
        .for_each(|(y, out_row)| {
            let vf = y as f32 / h.max(1) as f32;
            for x in 0..w {
                let uf = x as f32 / w.max(1) as f32;
                let idx = (y * w + x) * 4;

                let px: [u8; 4] = match kind {
                    TransitionKind::Cut => sample(frame_b, w, h, x, y),
                    TransitionKind::Smooth | TransitionKind::Dissolve => {
                        lerp_px(&frame_a[idx..idx + 4], &frame_b[idx..idx + 4], s)
                    }
                    TransitionKind::Wheel => {
                        // 360-degree clockwise radial clock-wheel sweep with smooth antialiased edge
                        let dx = uf - 0.5;
                        let dy = vf - 0.5;
                        let mut ang = dy.atan2(dx) + std::f32::consts::FRAC_PI_2;
                        if ang < 0.0 {
                            ang += std::f32::consts::TAU;
                        }
                        let norm = ang / std::f32::consts::TAU;
                        let feather = 0.025;
                        let m = ((s * (1.0 + feather) - norm) / feather).clamp(0.0, 1.0);
                        lerp_px(&frame_a[idx..idx + 4], &frame_b[idx..idx + 4], m)
                    }
                    TransitionKind::BlurFade => {
                        let blur_r = ((0.5 - (s - 0.5).abs()) * 10.0) as i32;
                        let pa = sample_box(frame_a, w, h, x as i32, y as i32, blur_r);
                        let pb = sample_box(frame_b, w, h, x as i32, y as i32, blur_r);
                        lerp_px(&pa, &pb, s)
                    }
                    TransitionKind::Flash => {
                        let flash = (1.0 - (s - 0.5).abs() * 2.0).clamp(0.0, 1.0);
                        let base = if s < 0.5 {
                            &frame_a[idx..idx + 4]
                        } else {
                            &frame_b[idx..idx + 4]
                        };
                        lerp_px(base, &[255, 255, 255, 255], flash)
                    }
                    TransitionKind::Swipe | TransitionKind::CopyMachine => {
                        let edge = 0.04;
                        let m = ((s * (1.0 + edge) - uf) / edge).clamp(0.0, 1.0);
                        let mut c = lerp_px(&frame_a[idx..idx + 4], &frame_b[idx..idx + 4], m);
                        if matches!(kind, TransitionKind::CopyMachine) && (uf - s).abs() < 0.015 {
                            c = lerp_px(&c, &[220, 245, 255, 255], 0.75);
                        }
                        c
                    }
                    TransitionKind::BarsSwipe => {
                        let bars = 8.0;
                        let local = (uf * bars).fract();
                        let bar_idx = (uf * bars).floor() / bars;
                        let prog = ((s * 1.4 - bar_idx * 0.4) / 1.0).clamp(0.0, 1.0);
                        if local < prog {
                            sample(frame_b, w, h, x, y)
                        } else {
                            sample(frame_a, w, h, x, y)
                        }
                    }
                    TransitionKind::SlideLeft | TransitionKind::LongSlide => {
                        let shift = (s * w as f32) as usize;
                        if x + shift < w {
                            sample(frame_a, w, h, x + shift, y)
                        } else {
                            sample(frame_b, w, h, x + shift - w, y)
                        }
                    }
                    TransitionKind::SideAway => {
                        let shift = (s * w as f32) as usize;
                        if x >= shift {
                            sample(frame_a, w, h, x - shift, y)
                        } else {
                            sample(frame_b, w, h, x, y)
                        }
                    }
                    TransitionKind::Cube => {
                        let split_x = ((1.0 - s) * w as f32) as usize;
                        if x < split_x {
                            let su = x as f32 / split_x.max(1) as f32;
                            let sx = (su * (w - 1) as f32) as usize;
                            let shade = 1.0 - 0.35 * s;
                            shade_px(sample(frame_a, w, h, sx, y), shade)
                        } else {
                            let su = (x - split_x) as f32 / (w - split_x).max(1) as f32;
                            let sx = (su * (w - 1) as f32) as usize;
                            let shade = 0.65 + 0.35 * s;
                            shade_px(sample(frame_b, w, h, sx, y), shade)
                        }
                    }
                    TransitionKind::SwingDoor => {
                        let scale_x = (1.0 - s).max(0.001);
                        let dx = (uf - 0.5) / scale_x + 0.5;
                        if (0.0..=1.0).contains(&dx) {
                            let sx = (dx * (w - 1) as f32) as usize;
                            shade_px(sample(frame_a, w, h, sx, y), 1.0 - 0.3 * s)
                        } else {
                            sample(frame_b, w, h, x, y)
                        }
                    }
                    TransitionKind::Squash => {
                        let scale_y = (1.0 - s).max(0.001);
                        let dy = (vf - 0.5) / scale_y + 0.5;
                        if (0.0..=1.0).contains(&dy) {
                            let sy = (dy * (h - 1) as f32) as usize;
                            sample(frame_a, w, h, x, sy)
                        } else {
                            sample(frame_b, w, h, x, y)
                        }
                    }
                    TransitionKind::Swoop | TransitionKind::Bowstring => {
                        let curve = (vf - 0.5).abs() * 0.25;
                        let thresh = (s * 1.25 - curve).clamp(0.0, 1.0);
                        if uf < thresh {
                            sample(frame_b, w, h, x, y)
                        } else {
                            sample(frame_a, w, h, x, y)
                        }
                    }
                    TransitionKind::Ripple => {
                        let dx = uf - 0.5;
                        let dy = vf - 0.5;
                        let dist = (dx * dx + dy * dy).sqrt();
                        let wave = ((dist * 32.0 - s * 18.0).sin() * 0.025 * (1.0 - s)).clamp(-0.08, 0.08);
                        let sx = ((uf + wave).clamp(0.0, 1.0) * (w - 1) as f32) as usize;
                        let sy = ((vf + wave).clamp(0.0, 1.0) * (h - 1) as f32) as usize;
                        lerp_px(&sample(frame_a, w, h, sx, sy), &sample(frame_b, w, h, sx, sy), s)
                    }
                    TransitionKind::PageCurl | TransitionKind::PageCurlWithShadow => {
                        let diag = (uf + vf) * 0.5;
                        let fold = 1.0 - s;
                        if diag > fold {
                            let px_b = sample(frame_b, w, h, x, y);
                            if matches!(kind, TransitionKind::PageCurlWithShadow) && (diag - fold) < 0.05 {
                                shade_px(px_b, 0.55 + (diag - fold) * 9.0)
                            } else {
                                px_b
                            }
                        } else {
                            sample(frame_a, w, h, x, y)
                        }
                    }
                    TransitionKind::Mod => {
                        let dx = uf - 0.5;
                        let dy = vf - 0.5;
                        let r = (dx * dx + dy * dy).sqrt() * 1.42;
                        if r < s {
                            sample(frame_b, w, h, x, y)
                        } else {
                            sample(frame_a, w, h, x, y)
                        }
                    }
                    TransitionKind::DisintegrateWithMask => {
                        let hash = (((x * 374761393 + y * 668265263) ^ (x * y)) & 0xFF) as f32 / 255.0;
                        if hash < s {
                            sample(frame_b, w, h, x, y)
                        } else {
                            sample(frame_a, w, h, x, y)
                        }
                    }
                    TransitionKind::Stinger(_) => {
                        let base = if t < stinger_cut_point {
                            sample(frame_a, w, h, x, y)
                        } else {
                            sample(frame_b, w, h, x, y)
                        };
                        if let Some(st) = stinger_frame {
                            if idx + 3 < st.len() {
                                let sa = st[idx + 3] as f32 / 255.0;
                                lerp_px(&base, &st[idx..idx + 4], sa)
                            } else {
                                base
                            }
                        } else {
                            // Clean gold-wipe fallback if stinger media file is missing
                            let bar = (1.0 - (t - stinger_cut_point).abs() * 3.5).clamp(0.0, 1.0);
                            lerp_px(&base, &[223, 155, 8, 255], bar * 0.85)
                        }
                    }
                };

                let o = x * 4;
                out_row[o] = px[0];
                out_row[o + 1] = px[1];
                out_row[o + 2] = px[2];
                out_row[o + 3] = 255;
            }
        });
}

#[inline]
fn sample(frame: &[u8], w: usize, h: usize, x: usize, y: usize) -> [u8; 4] {
    let cx = x.min(w - 1);
    let cy = y.min(h - 1);
    let i = (cy * w + cx) * 4;
    [frame[i], frame[i + 1], frame[i + 2], frame[i + 3]]
}

#[inline]
fn sample_box(frame: &[u8], w: usize, h: usize, x: i32, y: i32, r: i32) -> [u8; 4] {
    if r <= 0 {
        return sample(frame, w, h, x.clamp(0, w as i32 - 1) as usize, y.clamp(0, h as i32 - 1) as usize);
    }
    let p0 = sample(frame, w, h, x.clamp(0, w as i32 - 1) as usize, y.clamp(0, h as i32 - 1) as usize);
    let p1 = sample(frame, w, h, (x - r).clamp(0, w as i32 - 1) as usize, y.clamp(0, h as i32 - 1) as usize);
    let p2 = sample(frame, w, h, (x + r).clamp(0, w as i32 - 1) as usize, y.clamp(0, h as i32 - 1) as usize);
    let p3 = sample(frame, w, h, x.clamp(0, w as i32 - 1) as usize, (y - r).clamp(0, h as i32 - 1) as usize);
    let p4 = sample(frame, w, h, x.clamp(0, w as i32 - 1) as usize, (y + r).clamp(0, h as i32 - 1) as usize);
    [
        ((p0[0] as u32 + p1[0] as u32 + p2[0] as u32 + p3[0] as u32 + p4[0] as u32) / 5) as u8,
        ((p0[1] as u32 + p1[1] as u32 + p2[1] as u32 + p3[1] as u32 + p4[1] as u32) / 5) as u8,
        ((p0[2] as u32 + p1[2] as u32 + p2[2] as u32 + p3[2] as u32 + p4[2] as u32) / 5) as u8,
        255,
    ]
}

#[inline]
fn lerp_px(a: &[u8], b: &[u8], t: f32) -> [u8; 4] {
    let inv = 1.0 - t;
    [
        (a[0] as f32 * inv + b[0] as f32 * t) as u8,
        (a[1] as f32 * inv + b[1] as f32 * t) as u8,
        (a[2] as f32 * inv + b[2] as f32 * t) as u8,
        255,
    ]
}

#[inline]
fn shade_px(p: [u8; 4], factor: f32) -> [u8; 4] {
    [
        (p[0] as f32 * factor).clamp(0.0, 255.0) as u8,
        (p[1] as f32 * factor).clamp(0.0, 255.0) as u8,
        (p[2] as f32 * factor).clamp(0.0, 255.0) as u8,
        p[3],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_21_builtin_transitions_and_stinger_render_cleanly() {
        let w = 64u32;
        let h = 36u32;
        let mut frame_a = vec![20u8; (w * h * 4) as usize];
        let mut frame_b = vec![220u8; (w * h * 4) as usize];
        for px in frame_a.chunks_exact_mut(4) {
            px[3] = 255;
        }
        for px in frame_b.chunks_exact_mut(4) {
            px[3] = 255;
        }
        let mut out = vec![0u8; (w * h * 4) as usize];

        for &tk in TransitionKind::builtin_all() {
            blend_transition(tk, 0.5, w, h, &frame_a, &frame_b, None, 0.5, &mut out);
            assert_eq!(out.len(), (w * h * 4) as usize);
            assert_eq!(out[3], 255);
        }
        blend_transition(
            TransitionKind::Stinger(uuid::Uuid::new_v4()),
            0.5,
            w,
            h,
            &frame_a,
            &frame_b,
            None,
            0.5,
            &mut out,
        );
        assert_eq!(out[3], 255);
    }
}
