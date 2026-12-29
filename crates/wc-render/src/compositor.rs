use crate::effects::{apply_color_correction, apply_pixel_filters, evaluate_matte_alpha};
use crate::gpu::GpuCompositor;
use crate::transitions::blend_transition;
use crate::widgets::{
    render_broadcast_graphic_widget, render_clock_widget, render_comment_overlay_widget,
    render_emergency_slate, render_scoreboard_widget, render_smpte_bars, render_solid_color,
    render_text_widget, render_ticker_widget,
};
use rayon::prelude::*;
use std::collections::HashMap;
use std::process::{Command, Stdio};
use std::time::Instant;
use uuid::Uuid;
use wc_core::{
    FillMode, MotionDirection, ProjectDocument, Shot, ShotLayer, SourceSpec, TransitionKind,
    VideoFilter,
};
use wc_media::MediaEngine;

#[derive(Debug, Clone)]
pub struct TransitionProgress {
    pub active: bool,
    pub kind: TransitionKind,
    pub started_at: Instant,
    pub duration_secs: f32,
    pub from_live_shots: Vec<Option<Uuid>>,
    pub to_live_shots: Vec<Option<Uuid>>,
}

/// Real-time independent Preview & Program compositor supporting all 5 Master Layers,
/// multi-layer shots, effects, Chroma Key, 22 transitions, and live widgets.
pub struct CompositorEngine {
    width: u32,
    height: u32,
    pub preview_rgba: Vec<u8>,
    pub program_rgba: Vec<u8>,
    scratch_from: Vec<u8>,
    scratch_to: Vec<u8>,
    pub transition: Option<TransitionProgress>,
    pub gpu: Option<GpuCompositor>,
    stinger_cache: HashMap<String, Vec<Vec<u8>>>,
    start_time: Instant,
    pub rendered_frames: u64,
}

impl CompositorEngine {
    pub fn new(width: u32, height: u32) -> Self {
        let len = (width * height * 4) as usize;
        Self {
            width,
            height,
            preview_rgba: vec![0; len],
            program_rgba: vec![0; len],
            scratch_from: Vec::new(),
            scratch_to: Vec::new(),
            transition: None,
            gpu: GpuCompositor::try_init(),
            stinger_cache: HashMap::new(),
            start_time: Instant::now(),
            rendered_frames: 0,
        }
    }

    pub fn gpu_adapter_label(&self) -> String {
        match &self.gpu {
            Some(g) => format!("{} ({})", g.adapter_name, g.backend_name),
            None => "CPU Rayon Fallback (no headless GPU adapter)".into(),
        }
    }

    /// Sample exact RGB pixel from the live Preview canvas (used by Chroma Key Eyedropper)
    pub fn sample_preview_rgb(&self, u: f32, v: f32) -> [u8; 3] {
        if self.width == 0 || self.height == 0 {
            return [0, 177, 64];
        }
        let x = ((u.clamp(0.0, 1.0) * (self.width - 1) as f32).round() as u32).min(self.width - 1);
        let y = ((v.clamp(0.0, 1.0) * (self.height - 1) as f32).round() as u32).min(self.height - 1);
        let idx = ((y * self.width + x) * 4) as usize;
        if idx + 3 < self.preview_rgba.len() {
            [
                self.preview_rgba[idx],
                self.preview_rgba[idx + 1],
                self.preview_rgba[idx + 2],
            ]
        } else {
            [0, 177, 64]
        }
    }

    pub fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        let w = width.clamp(320, 3840);
        let h = height.clamp(180, 2160);
        if w == self.width && h == self.height {
            return;
        }
        self.width = w;
        self.height = h;
        let len = (w * h * 4) as usize;
        self.preview_rgba = vec![0; len];
        self.program_rgba = vec![0; len];
        self.scratch_from.clear();
        self.scratch_from.shrink_to_fit();
        self.scratch_to.clear();
        self.scratch_to.shrink_to_fit();
        self.stinger_cache.clear();
    }

    /// Trigger a live transition from current Program shots to current Preview shots
    pub fn start_transition(&mut self, doc: &mut ProjectDocument) {
        let from_ids: Vec<Option<Uuid>> = doc.master_layers.iter().map(|l| l.live_shot_id).collect();
        let to_ids: Vec<Option<Uuid>> = doc.master_layers.iter().map(|l| l.preview_shot_id).collect();
        let kind = doc.active_transition();
        let dur = if matches!(kind, TransitionKind::Cut) {
            0.0
        } else {
            doc.transition_duration_secs.clamp(0.05, 10.0)
        };

        // Commit new live shots immediately (or flip-flop preview with old live!)
        for (i, layer) in doc.master_layers.iter_mut().enumerate() {
            layer.live_shot_id = to_ids[i];
            if doc.flip_flop {
                layer.preview_shot_id = from_ids[i];
            }
        }

        if dur <= 0.01 {
            self.transition = None;
        } else {
            self.transition = Some(TransitionProgress {
                active: true,
                kind,
                started_at: Instant::now(),
                duration_secs: dur,
                from_live_shots: from_ids,
                to_live_shots: to_ids,
            });
        }
    }

    pub fn transition_fraction(&self) -> Option<f32> {
        let tr = self.transition.as_ref()?;
        let t = (tr.started_at.elapsed().as_secs_f32() / tr.duration_secs.max(0.01)).clamp(0.0, 1.0);
        Some(t)
    }

    /// Render BOTH independent Preview and Program canvases for the current frame
    pub fn render_tick(&mut self, doc: &ProjectDocument, media: &MediaEngine) {
        let time_secs = self.start_time.elapsed().as_secs_f64();

        // 1. Render Preview bus independently
        let preview_ids: Vec<Option<Uuid>> =
            doc.master_layers.iter().map(|l| l.preview_shot_id).collect();
        composite_bus(
            self.width,
            self.height,
            doc,
            &preview_ids,
            media,
            time_secs,
            MotionPhase::Static,
            &mut self.preview_rgba,
        );

        // 2. Render Program (Live) bus — with Smooth Motion Build-In/Out or Stinger alpha overlay if running
        let active_tr = self.transition.clone();
        let live_ids_now: Vec<Option<Uuid>> =
            doc.master_layers.iter().map(|l| l.live_shot_id).collect();
        let finished = if active_tr.is_none() && live_ids_now == preview_ids {
            // Preview and Program show identical shots: reuse the Preview render (one memcpy)
            // instead of compositing every layer a second time.
            self.program_rgba.copy_from_slice(&self.preview_rgba);
            false
        } else if let Some(tr) = active_tr {
            let len = (self.width * self.height * 4) as usize;
            if self.scratch_from.len() != len {
                self.scratch_from.resize(len, 0);
            }
            if self.scratch_to.len() != len {
                self.scratch_to.resize(len, 0);
            }
            let t = (tr.started_at.elapsed().as_secs_f32() / tr.duration_secs.max(0.01))
                .clamp(0.0, 1.0);
            let from_phase = if matches!(tr.kind, TransitionKind::Smooth) {
                MotionPhase::BuildOut(t)
            } else {
                MotionPhase::Static
            };
            let to_phase = if matches!(tr.kind, TransitionKind::Smooth) {
                MotionPhase::BuildIn(t)
            } else {
                MotionPhase::Static
            };
            composite_bus(
                self.width,
                self.height,
                doc,
                &tr.from_live_shots,
                media,
                time_secs,
                from_phase,
                &mut self.scratch_from,
            );
            // Reuse Preview render when incoming transition target is identical & Static
            // (eliminates redundant full-frame compositing right when hitting GO!)
            let to_buf: &[u8] = if matches!(to_phase, MotionPhase::Static)
                && tr.to_live_shots == preview_ids
            {
                &self.preview_rgba
            } else {
                composite_bus(
                    self.width,
                    self.height,
                    doc,
                    &tr.to_live_shots,
                    media,
                    time_secs,
                    to_phase,
                    &mut self.scratch_to,
                );
                &self.scratch_to
            };
            let (cut_pt, stinger_path) = match tr.kind {
                TransitionKind::Stinger(sid) => doc
                    .stingers
                    .iter()
                    .find(|s| s.id == sid)
                    .map(|s| (s.cut_point_fraction, Some(s.video_path.clone())))
                    .unwrap_or((0.5, None)),
                _ => (0.5, None),
            };
            let stinger_frame: Option<&[u8]> = stinger_path.and_then(|path| {
                if path.is_empty() {
                    return None;
                }
                if !self.stinger_cache.contains_key(&path) {
                    if self.stinger_cache.len() >= 3 {
                        self.stinger_cache.clear();
                    }
                    let frames = decode_stinger_rgba_frames(&path, self.width, self.height);
                    self.stinger_cache.insert(path.clone(), frames);
                }
                self.stinger_cache.get(&path).and_then(|frames| {
                    if frames.is_empty() {
                        None
                    } else {
                        let idx = ((t * (frames.len().saturating_sub(1)) as f32).round() as usize)
                            .min(frames.len() - 1);
                        Some(frames[idx].as_slice())
                    }
                })
            });
            blend_transition(
                tr.kind,
                t,
                self.width,
                self.height,
                &self.scratch_from,
                to_buf,
                stinger_frame,
                cut_pt,
                &mut self.program_rgba,
            );
            t >= 1.0
        } else {
            composite_bus(
                self.width,
                self.height,
                doc,
                &live_ids_now,
                media,
                time_secs,
                MotionPhase::Static,
                &mut self.program_rgba,
            );
            false
        };

        if finished {
            self.transition = None;
            // Keep scratch buffers warm to avoid 3+ MB reallocation hitches on future Preview -> Live GO cuts
        }

        // Apply live non-destructive Colour Grading (Primary, 4 Wheels, Curves, LUTs, Secondary HSL/Power Window, Split-Screen Wipe)
        if doc.color_grade.is_active_non_identity() {
            let tech_lut = crate::effects::load_cached_lut(&doc.color_grade.tech_lut_path);
            let creative_lut = crate::effects::load_cached_lut(&doc.color_grade.creative_lut_path);
            crate::grading::apply_color_grade_rgba(
                &mut self.preview_rgba,
                self.width,
                self.height,
                &doc.color_grade,
                tech_lut.as_deref(),
                creative_lut.as_deref(),
            );
            crate::grading::apply_color_grade_rgba(
                &mut self.program_rgba,
                self.width,
                self.height,
                &doc.color_grade,
                tech_lut.as_deref(),
                creative_lut.as_deref(),
            );
        }

        if doc.emergency_slate.active {
            let slate = render_emergency_slate(self.width, self.height, &doc.emergency_slate);
            if slate.len() == self.program_rgba.len() {
                self.program_rgba.copy_from_slice(&slate);
            }
        }
        self.rendered_frames += 1;
    }

    /// Alpha-composite a transparent RGBA graphics overlay (e.g. Church Livestream Lower Third / Scripture Overlay)
    /// directly onto Program output without interrupting active streams or requiring extra encoding.
    pub fn composite_alpha_overlay_onto_program(&mut self, overlay_rgba: &[u8]) {
        if overlay_rgba.len() != self.program_rgba.len() {
            return;
        }
        for (dst, src) in self
            .program_rgba
            .chunks_exact_mut(4)
            .zip(overlay_rgba.chunks_exact(4))
        {
            let sa = src[3] as u32;
            if sa == 0 {
                continue;
            }
            if sa == 255 {
                dst[0] = src[0];
                dst[1] = src[1];
                dst[2] = src[2];
                dst[3] = 255;
            } else {
                let inv = 255 - sa;
                dst[0] = ((src[0] as u32 * sa + dst[0] as u32 * inv) / 255) as u8;
                dst[1] = ((src[1] as u32 * sa + dst[1] as u32 * inv) / 255) as u8;
                dst[2] = ((src[2] as u32 * sa + dst[2] as u32 * inv) / 255) as u8;
                dst[3] = 255;
            }
        }
    }

    /// Render a single shot thumbnail at small resolution for the Shot Bin
    pub fn render_shot_thumbnail(
        &self,
        shot: &Shot,
        media: &MediaEngine,
        thumb_w: u32,
        thumb_h: u32,
    ) -> Vec<u8> {
        let mut out = vec![0u8; (thumb_w * thumb_h * 4) as usize];
        // Dark checkerboard/broadcast backdrop
        for p in out.chunks_exact_mut(4) {
            p[0] = 18;
            p[1] = 20;
            p[2] = 25;
            p[3] = 255;
        }
        let time_secs = self.start_time.elapsed().as_secs_f64();
        for layer in shot.layers.iter().rev() {
            if layer.visible {
                composite_shot_layer(&mut out, thumb_w, thumb_h, layer, media, time_secs, MotionPhase::Static);
            }
        }
        out
    }
}

#[derive(Copy, Clone)]
enum MotionPhase {
    Static,
    BuildIn(f32),
    BuildOut(f32),
}

fn direction_vec(dir: MotionDirection) -> (f32, f32) {
    match dir {
        MotionDirection::Middle => (0.0, 0.0),
        MotionDirection::Left => (-2.0, 0.0),
        MotionDirection::Right => (2.0, 0.0),
        MotionDirection::Top => (0.0, -2.0),
        MotionDirection::Bottom => (0.0, 2.0),
        MotionDirection::TopLeft => (-2.0, -2.0),
        MotionDirection::TopRight => (2.0, -2.0),
        MotionDirection::BottomLeft => (-2.0, 2.0),
        MotionDirection::BottomRight => (2.0, 2.0),
    }
}

/// Decode alpha-channel Stinger video frames via FFmpeg (capped to 60 frames for instant playback)
fn decode_stinger_rgba_frames(path: &str, w: u32, h: u32) -> Vec<Vec<u8>> {
    let Ok(out) = Command::new("ffmpeg")
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-i",
            path,
            "-vf",
            &format!("scale={w}:{h},format=rgba"),
            "-frames:v",
            "60",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "pipe:1",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
    else {
        return Vec::new();
    };
    let frame_len = (w * h * 4) as usize;
    if frame_len == 0 || out.stdout.len() < frame_len {
        return Vec::new();
    }
    out.stdout
        .chunks_exact(frame_len)
        .map(|c| c.to_vec())
        .collect()
}

fn composite_bus(
    w: u32,
    h: u32,
    doc: &ProjectDocument,
    shot_ids: &[Option<Uuid>],
    media: &MediaEngine,
    time_secs: f64,
    phase: MotionPhase,
    out: &mut [u8],
) {
    // Clear canvas to broadcast black
    for px in out.chunks_exact_mut(4) {
        px[0] = 0;
        px[1] = 0;
        px[2] = 0;
        px[3] = 255;
    }

    // Stacking order: bottom-most Master Layer up to Main Layer 1 (index 0, top)
    for ml_idx in (0..doc.master_layers.len()).rev() {
        let Some(ml) = doc.master_layers.get(ml_idx) else {
            continue;
        };
        if !ml.visible {
            continue;
        }
        let Some(sid) = shot_ids.get(ml_idx).copied().flatten() else {
            continue;
        };
        let Some(shot) = ml.shots.iter().find(|s| s.id == sid) else {
            continue;
        };

        // Handle playlist shot active item or regular shot layers
        if let Some(pl) = &shot.playlist {
            if let Some(item) = pl.items.get(pl.active_index) {
                let mut tmp = ShotLayer::new(item.name.clone(), item.source.clone());
                tmp.id = item.id;
                composite_shot_layer(out, w, h, &tmp, media, time_secs, phase);
            }
        } else {
            // Inside a shot, layers[0] is front-most, layers[last] is back-most
            for layer in shot.layers.iter().rev() {
                if layer.visible {
                    composite_shot_layer(out, w, h, layer, media, time_secs, phase);
                }
            }
        }
    }
}

fn composite_shot_layer(
    dst: &mut [u8],
    dst_w: u32,
    dst_h: u32,
    layer: &ShotLayer,
    media: &MediaEngine,
    time_secs: f64,
    phase: MotionPhase,
) {
    if !layer.source.has_video() || layer.video.opacity <= 0.005 {
        return;
    }

    // Obtain source RGBA pixels
    let owned_buf: Vec<u8>;
    let shared_buf: std::sync::Arc<Vec<u8>>;
    let (src_rgba, src_w, src_h): (&[u8], u32, u32) = match &layer.source {
        SourceSpec::SolidColorWidget(cfg) => {
            owned_buf = render_solid_color(dst_w, dst_h, cfg, time_secs);
            (&owned_buf, dst_w, dst_h)
        }
        SourceSpec::TextWidget(cfg) => {
            owned_buf = render_text_widget(dst_w, dst_h, cfg, time_secs);
            (&owned_buf, dst_w, dst_h)
        }
        SourceSpec::ClockWidget(cfg) => {
            owned_buf = render_clock_widget(dst_w, dst_h, cfg);
            (&owned_buf, dst_w, dst_h)
        }
        SourceSpec::ScoreboardWidget(cfg) => {
            owned_buf = render_scoreboard_widget(dst_w, dst_h, cfg);
            (&owned_buf, dst_w, dst_h)
        }
        SourceSpec::TickerWidget(cfg) => {
            owned_buf = render_ticker_widget(dst_w, dst_h, cfg, time_secs);
            (&owned_buf, dst_w, dst_h)
        }
        SourceSpec::CommentOverlayWidget(cfg) => {
            owned_buf = render_comment_overlay_widget(dst_w, dst_h, cfg);
            (&owned_buf, dst_w, dst_h)
        }
        SourceSpec::BroadcastGraphic(cfg) => {
            owned_buf = render_broadcast_graphic_widget(dst_w, dst_h, cfg, time_secs);
            (&owned_buf, dst_w, dst_h)
        }
        SourceSpec::ChurchWidget(cfg) => {
            let (slide, theme) = cfg.to_slide_and_theme();
            let loaded_img = slide
                .image_path
                .as_deref()
                .and_then(|p| media.load_image_cached(p));
            let img_ref = loaded_img
                .as_ref()
                .map(|f| (f.rgba.as_slice(), f.width, f.height));
            owned_buf = crate::church_render::render_church_slide(
                dst_w,
                dst_h,
                &slide,
                &theme,
                time_secs,
                img_ref,
            );
            (&owned_buf, dst_w, dst_h)
        }
        SourceSpec::TestSignalPattern { label } => {
            owned_buf = render_smpte_bars(dst_w, dst_h, time_secs, label);
            (&owned_buf, dst_w, dst_h)
        }
        SourceSpec::ImageCarouselWidget(cfg) => {
            if cfg.image_paths.is_empty() {
                return;
            }
            let idx = ((time_secs / cfg.interval_secs.max(0.5) as f64) as usize)
                % cfg.image_paths.len();
            if let Some(frame) = media.load_image_cached(&cfg.image_paths[idx]) {
                // Zero-copy: share decoded image via Arc instead of cloning megabytes each frame
                shared_buf = frame.rgba.clone();
                (shared_buf.as_slice(), frame.width, frame.height)
            } else {
                return;
            }
        }
        _ => {
            if let Some(frame) = media.latest_frame(layer.id) {
                // Zero-copy: share decoded video frame via Arc (was a full multi-MB clone per layer per frame)
                shared_buf = frame.rgba.clone();
                (shared_buf.as_slice(), frame.width, frame.height)
            } else {
                // Source connecting placeholder badge
                let label = format!("CONNECTING: {}", layer.name);
                owned_buf = render_smpte_bars(dst_w.min(640), dst_h.min(360), time_secs, &label);
                (&owned_buf, dst_w.min(640), dst_h.min(360))
            }
        }
    };

    // Compute layer target rectangle in destination canvas pixels
    let vp = &layer.video;
    let src_aspect = src_w as f32 / src_h.max(1) as f32;
    let dst_aspect = dst_w as f32 / dst_h.max(1) as f32;

    let (base_w, base_h) = match vp.fill_mode {
        FillMode::StretchToFill => (dst_w as f32, dst_h as f32),
        FillMode::FillWidth => (dst_w as f32, dst_w as f32 / src_aspect),
        FillMode::FillHeight => (dst_h as f32 * src_aspect, dst_h as f32),
        FillMode::LockAspectRatio => {
            if src_aspect > dst_aspect {
                (dst_w as f32, dst_w as f32 / src_aspect)
            } else {
                (dst_h as f32 * src_aspect, dst_h as f32)
            }
        }
    };

    // Apply Smooth Motion Build-In / Build-Out curves from `layer.motion` (`vamPreviewEditPanelMotionGlass`)
    let mut motion_dx = 0.0_f32;
    let mut motion_dy = 0.0_f32;
    let mut motion_scale = 1.0_f32;
    let mut motion_rot = 0.0_f32;
    let mut motion_alpha = 1.0_f32;
    match phase {
        MotionPhase::Static => {}
        MotionPhase::BuildIn(t) => {
            let ease = t * t * (3.0 - 2.0 * t);
            let rem = 1.0 - ease;
            let (ox, oy) = direction_vec(layer.motion.in_direction);
            motion_dx = ox * rem;
            motion_dy = oy * rem;
            if layer.motion.fade_in {
                motion_alpha = ease;
            }
            if layer.motion.scale_in {
                motion_scale = (0.1 + 0.9 * ease).max(0.05);
            }
            if layer.motion.spin_in {
                motion_rot = -360.0 * rem;
            }
        }
        MotionPhase::BuildOut(t) => {
            let ease = t * t * (3.0 - 2.0 * t);
            let (ox, oy) = direction_vec(layer.motion.out_direction);
            motion_dx = ox * ease;
            motion_dy = oy * ease;
            if layer.motion.fade_out {
                motion_alpha = 1.0 - ease;
            }
            if layer.motion.scale_out {
                motion_scale = (1.0 - 0.9 * ease).max(0.05);
            }
            if layer.motion.spin_out {
                motion_rot = 360.0 * ease;
            }
        }
    }
    if motion_alpha <= 0.005 {
        return;
    }

    // 3D X/Y tilt foreshortening approximation
    let persp_x = vp.rot_y.to_radians().cos().abs().max(0.15);
    let persp_y = vp.rot_x.to_radians().cos().abs().max(0.15);

    let layer_w = (base_w * vp.scale_x * vp.uniform_scale * motion_scale * persp_x).max(2.0);
    let layer_h = (base_h * vp.scale_y * vp.uniform_scale * motion_scale * persp_y).max(2.0);

    let center_x = dst_w as f32 * 0.5 + (vp.pos_x + motion_dx) * (dst_w as f32 * 0.5);
    let center_y = dst_h as f32 * 0.5 + (vp.pos_y + motion_dy) * (dst_h as f32 * 0.5);

    let rot_rad = -(vp.rot_z + motion_rot).to_radians();
    let cos_r = rot_rad.cos();
    let sin_r = rot_rad.sin();

    // Optional drop shadow behind layer
    if vp.drop_shadow.enabled && vp.drop_shadow.opacity > 0.01 {
        let ang = vp.drop_shadow.angle.to_radians();
        let sx = (center_x + ang.cos() * vp.drop_shadow.offset - layer_w * 0.5) as i32;
        let sy = (center_y + ang.sin() * vp.drop_shadow.offset - layer_h * 0.5) as i32;
        let sc = [
            vp.drop_shadow.color[0],
            vp.drop_shadow.color[1],
            vp.drop_shadow.color[2],
            (vp.drop_shadow.opacity * 255.0) as u8,
        ];
        crate::widgets::fill_rect(dst, dst_w, dst_h, sx, sy, layer_w as i32, layer_h as i32, sc);
    }

    // Check if blur filter is active (simple fast kernel tap)
    let blur_radius = layer
        .filters
        .iter()
        .find_map(|f| match f {
            VideoFilter::Blur { enabled: true, radius } => Some(*radius),
            VideoFilter::BackgroundBlur { enabled: true, strength } => Some(*strength * 6.0),
            _ => None,
        })
        .unwrap_or(0.0);

    // Bounding box in destination canvas
    if dst_w == 0 || dst_h == 0 || src_w == 0 || src_h == 0 {
        return;
    }
    let half_diag = ((layer_w * 0.5).powi(2) + (layer_h * 0.5).powi(2)).sqrt() + vp.border.width + 2.0;
    let y_min = ((center_y - half_diag).floor() as i32).clamp(0, dst_h as i32 - 1) as usize;
    let y_max = ((center_y + half_diag).ceil() as i32).clamp(0, dst_h as i32) as usize;
    let x_min = ((center_x - half_diag).floor() as i32).clamp(0, dst_w as i32 - 1) as usize;
    let x_max = ((center_x + half_diag).ceil() as i32).clamp(0, dst_w as i32) as usize;

    let crop_l = vp.crop.left.clamp(0.0, 0.49);
    let crop_r = vp.crop.right.clamp(0.0, 0.49);
    let crop_t = vp.crop.top.clamp(0.0, 0.49);
    let crop_b = vp.crop.bottom.clamp(0.0, 0.49);

    let has_cc = (vp.color.brightness).abs() > 0.005
        || (vp.color.contrast - 1.0).abs() > 0.005
        || (vp.color.gamma - 1.0).abs() > 0.005
        || (vp.color.saturation - 1.0).abs() > 0.005
        || (vp.color.hue_shift).abs() > 0.5;
    let has_filters = !layer.filters.is_empty();
    let has_matte = !matches!(vp.border.matte, wc_core::MatteShape::None)
        || vp.border.corner_radius > 0.005
        || vp.border.feather > 0.005;
    let border_u = (vp.border.width / layer_w.max(1.0)).clamp(0.0, 0.25);
    let border_v = (vp.border.width / layer_h.max(1.0)).clamp(0.0, 0.25);

    // Ultra-fast blit path for the common case: full-frame, unrotated, uncropped, opaque,
    // no color correction, no filters, no border/matte -> skips 400k+ trig/float ops per frame!
    let is_identity_full = src_w == dst_w
        && src_h == dst_h
        && (vp.opacity * motion_alpha) >= 0.996
        && vp.pos_x.abs() < 0.001
        && vp.pos_y.abs() < 0.001
        && motion_dx.abs() < 0.001
        && motion_dy.abs() < 0.001
        && (vp.scale_x * vp.uniform_scale * motion_scale * persp_x - 1.0).abs() < 0.002
        && (vp.scale_y * vp.uniform_scale * motion_scale * persp_y - 1.0).abs() < 0.002
        && rot_rad.abs() < 0.001
        && crop_l < 0.001
        && crop_r < 0.001
        && crop_t < 0.001
        && crop_b < 0.001
        && vp.border.width <= 0.5
        && !has_cc
        && !has_filters
        && !has_matte
        && src_rgba.len() == dst.len();
    if is_identity_full {
        // Check if source is fully opaque (sample 4 corners + center) or alpha-blend fast
        let n = dst.len();
        let all_opaque = src_rgba[3] == 255
            && src_rgba[n - 1] == 255
            && src_rgba[(n / 2) | 3] == 255
            && src_rgba[((dst_w as usize - 1) * 4) + 3] == 255;
        if all_opaque {
            dst.copy_from_slice(src_rgba);
        } else {
            for (d, s) in dst.chunks_exact_mut(4).zip(src_rgba.chunks_exact(4)) {
                let sa = s[3] as u32;
                if sa == 0 {
                    continue;
                } else if sa == 255 {
                    d[0] = s[0];
                    d[1] = s[1];
                    d[2] = s[2];
                    d[3] = 255;
                } else {
                    let inv = 255 - sa;
                    d[0] = ((s[0] as u32 * sa + d[0] as u32 * inv) / 255) as u8;
                    d[1] = ((s[1] as u32 * sa + d[1] as u32 * inv) / 255) as u8;
                    d[2] = ((s[2] as u32 * sa + d[2] as u32 * inv) / 255) as u8;
                    d[3] = 255;
                }
            }
        }
        return;
    }

    let dw = dst_w as usize;
    let row_bytes = dw * 4;

    // Batch rows into larger parallel jobs so rayon workers don't burn CPU on scheduling/spinning
    dst[y_min * row_bytes..y_max * row_bytes]
        .par_chunks_exact_mut(row_bytes)
        .enumerate()
        .with_min_len(48)
        .for_each(|(dy_rel, out_row)| {
            let py = (y_min + dy_rel) as f32 + 0.5;
            let ry = py - center_y;
            for px_i in x_min..x_max {
                let px = px_i as f32 + 0.5;
                let rx = px - center_x;

                let lx = rx * cos_r - ry * sin_r;
                let ly = rx * sin_r + ry * cos_r;

                let u = lx / layer_w + 0.5;
                let v = ly / layer_h + 0.5;

                if u < crop_l || u > (1.0 - crop_r) || v < crop_t || v > (1.0 - crop_b) {
                    continue;
                }

                // Border check
                if vp.border.width > 0.5
                    && (u < crop_l + border_u
                        || u > 1.0 - crop_r - border_u
                        || v < crop_t + border_v
                        || v > 1.0 - crop_b - border_v)
                {
                    let o = px_i * 4;
                    let ba = (vp.border.color[3] as f32 / 255.0) * vp.opacity;
                    let inv = 1.0 - ba;
                    out_row[o] = (vp.border.color[0] as f32 * ba + out_row[o] as f32 * inv) as u8;
                    out_row[o + 1] =
                        (vp.border.color[1] as f32 * ba + out_row[o + 1] as f32 * inv) as u8;
                    out_row[o + 2] =
                        (vp.border.color[2] as f32 * ba + out_row[o + 2] as f32 * inv) as u8;
                    continue;
                }

                let sx = ((u * (src_w - 1) as f32) as u32).min(src_w - 1);
                let sy = ((v * (src_h - 1) as f32) as u32).min(src_h - 1);
                let si = ((sy * src_w + sx) * 4) as usize;

                let (mut r, mut g, mut b, mut a) = if blur_radius > 0.8 {
                    let br = (blur_radius as i32).clamp(1, 8);
                    let mut acc = [0.0_f32; 4];
                    for (ox, oy) in [(0, 0), (-br, 0), (br, 0), (0, -br), (0, br)] {
                        let nx = (sx as i32 + ox).clamp(0, src_w as i32 - 1) as u32;
                        let ny = (sy as i32 + oy).clamp(0, src_h as i32 - 1) as u32;
                        let ni = ((ny * src_w + nx) * 4) as usize;
                        acc[0] += src_rgba[ni] as f32;
                        acc[1] += src_rgba[ni + 1] as f32;
                        acc[2] += src_rgba[ni + 2] as f32;
                        acc[3] += src_rgba[ni + 3] as f32;
                    }
                    (
                        acc[0] / (5.0 * 255.0),
                        acc[1] / (5.0 * 255.0),
                        acc[2] / (5.0 * 255.0),
                        acc[3] / (5.0 * 255.0),
                    )
                } else {
                    (
                        src_rgba[si] as f32 / 255.0,
                        src_rgba[si + 1] as f32 / 255.0,
                        src_rgba[si + 2] as f32 / 255.0,
                        src_rgba[si + 3] as f32 / 255.0,
                    )
                };

                if a <= 0.002 {
                    continue;
                }

                if has_cc {
                    (r, g, b) = apply_color_correction(r, g, b, &vp.color);
                }
                if has_filters {
                    (r, g, b, a) = apply_pixel_filters(r, g, b, a, u, v, &layer.filters);
                }
                if has_matte {
                    a *= evaluate_matte_alpha(
                        u,
                        v,
                        vp.border.matte,
                        vp.border.corner_radius,
                        vp.border.feather,
                    );
                }

                a *= vp.opacity * motion_alpha;
                if a <= 0.002 {
                    continue;
                }

                let o = px_i * 4;
                if a >= 0.996 {
                    out_row[o] = (r * 255.0) as u8;
                    out_row[o + 1] = (g * 255.0) as u8;
                    out_row[o + 2] = (b * 255.0) as u8;
                } else {
                    let inv = 1.0 - a;
                    out_row[o] = (r * 255.0 * a + out_row[o] as f32 * inv) as u8;
                    out_row[o + 1] = (g * 255.0 * a + out_row[o + 1] as f32 * inv) as u8;
                    out_row[o + 2] = (b * 255.0 * a + out_row[o + 2] as f32 * inv) as u8;
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use wc_core::default_project_document;

    #[test]
    fn preview_and_program_render_independently_and_transition() {
        let mut doc = default_project_document();
        let media = MediaEngine::new();
        let mut comp = CompositorEngine::new(320, 180);

        comp.render_tick(&doc, &media);
        // Preview has Lower Third on Layer 1 + Backdrop on Layer 4; Program has only Backdrop on Layer 4
        assert_ne!(comp.preview_rgba, comp.program_rgba);

        doc.active_transition_slot = 0; // Cut
        comp.start_transition(&mut doc);
        comp.render_tick(&doc, &media);
        // After Cut, Program matches Preview
        assert_eq!(comp.preview_rgba, comp.program_rgba);
    }

    #[test]
    fn thumbnails_and_all_default_widgets_render_at_small_and_large_sizes() {
        let doc = default_project_document();
        let media = MediaEngine::new();
        let comp = CompositorEngine::new(960, 540);

        for (w, h) in [(64, 36), (96, 54), (160, 90), (320, 180), (960, 540)] {
            for layer in &doc.master_layers {
                for shot in &layer.shots {
                    let rgba = comp.render_shot_thumbnail(shot, &media, w, h);
                    assert_eq!(rgba.len(), (w * h * 4) as usize);
                }
            }
        }
    }
}
