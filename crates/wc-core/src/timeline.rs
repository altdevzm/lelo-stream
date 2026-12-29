use crate::model::{MediaKind, TransitionKind};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TimelineTrackKind {
    Video,
    Audio,
    Graphics,
    Adjustment,
}

impl TimelineTrackKind {
    pub fn prefix(self) -> &'static str {
        match self {
            Self::Video => "V",
            Self::Audio => "A",
            Self::Graphics => "G",
            Self::Adjustment => "ADJ",
        }
    }

    pub fn default_color(self) -> [u8; 3] {
        match self {
            Self::Video => [66, 134, 212],
            Self::Audio => [58, 168, 118],
            Self::Graphics => [216, 148, 42],
            Self::Adjustment => [162, 92, 214],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EditTool {
    Select,
    Blade,
    Trim,
    Ripple,
    Roll,
    Slip,
    Slide,
    RangeSelect,
}

impl Default for EditTool {
    fn default() -> Self {
        Self::Select
    }
}

impl EditTool {
    pub fn all() -> &'static [Self] {
        &[
            Self::Select,
            Self::Blade,
            Self::Trim,
            Self::Ripple,
            Self::Roll,
            Self::Slip,
            Self::Slide,
            Self::RangeSelect,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Select => "Select (V)",
            Self::Blade => "Blade (B)",
            Self::Trim => "Trim (T)",
            Self::Ripple => "Ripple",
            Self::Roll => "Roll (N)",
            Self::Slip => "Slip (Y)",
            Self::Slide => "Slide (U)",
            Self::RangeSelect => "Range (R)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum KeyframeInterpolation {
    Linear,
    EaseIn,
    EaseOut,
    EaseInOut,
    Bezier { cp1: [f32; 2], cp2: [f32; 2] },
}

impl KeyframeInterpolation {
    pub fn label(self) -> &'static str {
        match self {
            Self::Linear => "Linear",
            Self::EaseIn => "Ease In",
            Self::EaseOut => "Ease Out",
            Self::EaseInOut => "Ease In/Out",
            Self::Bezier { .. } => "Cubic Bezier",
        }
    }

    pub fn eval_t(self, t: f32) -> f32 {
        let u = t.clamp(0.0, 1.0);
        match self {
            Self::Linear => u,
            Self::EaseIn => u * u * u,
            Self::EaseOut => {
                let inv = 1.0 - u;
                1.0 - inv * inv * inv
            }
            Self::EaseInOut => {
                if u < 0.5 {
                    4.0 * u * u * u
                } else {
                    1.0 - (-2.0 * u + 2.0).powi(3) * 0.5
                }
            }
            Self::Bezier { cp1, cp2 } => cubic_bezier_y_for_x(u, cp1[0], cp1[1], cp2[0], cp2[1]),
        }
    }
}

/// Evaluate cubic Bezier Y(t) at normalized horizontal progress `x` in [0, 1] using Newton-Raphson
fn cubic_bezier_y_for_x(x: f32, x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    let mut t = x;
    for _ in 0..8 {
        let inv = 1.0 - t;
        let bx = 3.0 * inv * inv * t * x1 + 3.0 * inv * t * t * x2 + t * t * t;
        let dx = 3.0 * inv * inv * x1 + 6.0 * inv * t * (x2 - x1) + 3.0 * t * t * (1.0 - x2);
        let err = bx - x;
        if err.abs() < 1e-5 || dx.abs() < 1e-6 {
            break;
        }
        t = (t - err / dx).clamp(0.0, 1.0);
    }
    let inv = 1.0 - t;
    (3.0 * inv * inv * t * y1 + 3.0 * inv * t * t * y2 + t * t * t).clamp(-0.5, 1.5)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AnimatableProperty {
    PosX,
    PosY,
    Scale,
    Rotation,
    Opacity,
    Volume,
}

impl AnimatableProperty {
    pub fn all() -> &'static [Self] {
        &[
            Self::PosX,
            Self::PosY,
            Self::Scale,
            Self::Rotation,
            Self::Opacity,
            Self::Volume,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::PosX => "Position X",
            Self::PosY => "Position Y",
            Self::Scale => "Scale",
            Self::Rotation => "Rotation",
            Self::Opacity => "Opacity",
            Self::Volume => "Volume",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Keyframe {
    pub time_secs: f64, // clip-relative seconds
    pub value: f32,
    pub interpolation: KeyframeInterpolation,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyframeTrack {
    pub property: AnimatableProperty,
    pub keyframes: Vec<Keyframe>,
}

impl KeyframeTrack {
    pub fn evaluate(&self, clip_rel_secs: f64) -> Option<f32> {
        if self.keyframes.is_empty() {
            return None;
        }
        if self.keyframes.len() == 1 || clip_rel_secs <= self.keyframes[0].time_secs {
            return Some(self.keyframes[0].value);
        }
        let last = self.keyframes.last().unwrap();
        if clip_rel_secs >= last.time_secs {
            return Some(last.value);
        }
        for w in self.keyframes.windows(2) {
            let (a, b) = (&w[0], &w[1]);
            if clip_rel_secs >= a.time_secs && clip_rel_secs <= b.time_secs {
                let span = (b.time_secs - a.time_secs).max(1e-6);
                let raw_t = ((clip_rel_secs - a.time_secs) / span) as f32;
                let eased = a.interpolation.eval_t(raw_t);
                return Some(a.value + (b.value - a.value) * eased);
            }
        }
        Some(last.value)
    }

    pub fn upsert(&mut self, time_secs: f64, value: f32, interpolation: KeyframeInterpolation) {
        if let Some(existing) = self
            .keyframes
            .iter_mut()
            .find(|k| (k.time_secs - time_secs).abs() < 0.02)
        {
            existing.value = value;
            existing.interpolation = interpolation;
        } else {
            self.keyframes.push(Keyframe {
                time_secs,
                value,
                interpolation,
            });
            self.keyframes
                .sort_by(|a, b| a.time_secs.total_cmp(&b.time_secs));
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClipTransition {
    pub kind: TransitionKind,
    pub duration_secs: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaBinItem {
    pub id: Uuid,
    pub name: String,
    pub folder: String,
    pub path: String,
    pub kind: MediaKind,
    pub duration_secs: f64,
    pub width: u32,
    pub height: u32,
    pub fps: f32,
    pub audio_channels: u32,
    pub proxy_path: Option<String>,
    pub missing: bool,
    #[serde(default)]
    pub waveform_peaks: Vec<f32>,
    #[serde(default)]
    pub origin: String, // "Imported", "Live Recording", "Instant Replay"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimelineClip {
    pub id: Uuid,
    pub media_id: Option<Uuid>,
    pub name: String,
    pub source_path: String,
    pub kind: MediaKind,
    pub start_secs: f64,
    pub duration_secs: f64,
    pub source_in_secs: f64,
    pub source_out_secs: f64,
    pub speed: f32,
    pub reversed: bool,
    pub freeze_frame_secs: Option<f64>,
    pub volume: f32,
    pub fade_in_secs: f64,
    pub fade_out_secs: f64,
    pub opacity: f32,
    pub pos_x: f32,
    pub pos_y: f32,
    pub scale: f32,
    pub rotation_deg: f32,
    pub transition_in: Option<ClipTransition>,
    pub transition_out: Option<ClipTransition>,
    #[serde(default)]
    pub keyframe_tracks: Vec<KeyframeTrack>,
    pub color: [u8; 3],
    pub disabled: bool,
    #[serde(default)]
    pub waveform_peaks: Vec<f32>,
}

impl TimelineClip {
    pub fn from_bin_item(item: &MediaBinItem, start_secs: f64, color: [u8; 3]) -> Self {
        let dur = item.duration_secs.max(5.0_f64.min(if item.kind == MediaKind::Image { 5.0 } else { 10.0 }));
        let actual_dur = if item.duration_secs > 0.05 {
            item.duration_secs
        } else {
            dur
        };
        Self {
            id: Uuid::new_v4(),
            media_id: Some(item.id),
            name: item.name.clone(),
            source_path: item.path.clone(),
            kind: item.kind,
            start_secs: start_secs.max(0.0),
            duration_secs: actual_dur,
            source_in_secs: 0.0,
            source_out_secs: actual_dur,
            speed: 1.0,
            reversed: false,
            freeze_frame_secs: None,
            volume: 1.0,
            fade_in_secs: 0.0,
            fade_out_secs: 0.0,
            opacity: 1.0,
            pos_x: 0.0,
            pos_y: 0.0,
            scale: 1.0,
            rotation_deg: 0.0,
            transition_in: None,
            transition_out: None,
            keyframe_tracks: Vec::new(),
            color,
            disabled: false,
            waveform_peaks: item.waveform_peaks.clone(),
        }
    }

    pub fn end_secs(&self) -> f64 {
        self.start_secs + self.duration_secs
    }

    /// Evaluate an animated property at timeline time `t` (falling back to clip base value)
    pub fn eval_property(&self, prop: AnimatableProperty, timeline_secs: f64) -> f32 {
        let rel = (timeline_secs - self.start_secs).clamp(0.0, self.duration_secs);
        if let Some(tr) = self.keyframe_tracks.iter().find(|k| k.property == prop) {
            if let Some(v) = tr.evaluate(rel) {
                return v;
            }
        }
        match prop {
            AnimatableProperty::PosX => self.pos_x,
            AnimatableProperty::PosY => self.pos_y,
            AnimatableProperty::Scale => self.scale,
            AnimatableProperty::Rotation => self.rotation_deg,
            AnimatableProperty::Opacity => self.opacity,
            AnimatableProperty::Volume => self.volume,
        }
    }

    pub fn upsert_keyframe(
        &mut self,
        prop: AnimatableProperty,
        timeline_secs: f64,
        value: f32,
        interp: KeyframeInterpolation,
    ) {
        let rel = (timeline_secs - self.start_secs).clamp(0.0, self.duration_secs);
        if let Some(tr) = self.keyframe_tracks.iter_mut().find(|k| k.property == prop) {
            tr.upsert(rel, value, interp);
        } else {
            let mut tr = KeyframeTrack {
                property: prop,
                keyframes: Vec::new(),
            };
            tr.upsert(rel, value, interp);
            self.keyframe_tracks.push(tr);
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimelineTrack {
    pub id: Uuid,
    pub name: String,
    pub kind: TimelineTrackKind,
    pub height_px: f32,
    pub muted: bool,
    pub solo: bool,
    pub hidden: bool,
    pub locked: bool,
    pub clips: Vec<TimelineClip>,
}

impl TimelineTrack {
    pub fn new(name: impl Into<String>, kind: TimelineTrackKind) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            kind,
            height_px: 42.0,
            muted: false,
            solo: false,
            hidden: false,
            locked: false,
            clips: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimelineSequence {
    pub id: Uuid,
    pub name: String,
    pub fps: u32,
    pub width: u32,
    pub height: u32,
    pub playhead_secs: f64,
    pub in_point_secs: Option<f64>,
    pub out_point_secs: Option<f64>,
    #[serde(skip)]
    pub playing: bool,
    #[serde(skip)]
    pub playback_speed: f32,
    pub zoom_px_per_sec: f32,
    pub snapping: bool,
    pub use_proxies: bool,
    pub tracks: Vec<TimelineTrack>,
}

impl Default for TimelineSequence {
    fn default() -> Self {
        Self {
            id: Uuid::new_v4(),
            name: "Main Sequence 1".to_string(),
            fps: 30,
            width: 1920,
            height: 1080,
            playhead_secs: 0.0,
            in_point_secs: None,
            out_point_secs: None,
            playing: false,
            playback_speed: 1.0,
            zoom_px_per_sec: 48.0,
            snapping: true,
            use_proxies: false,
            tracks: vec![
                TimelineTrack::new("G1 · Graphics & Titles", TimelineTrackKind::Graphics),
                TimelineTrack::new("V2 · B-Roll / Overlay", TimelineTrackKind::Video),
                TimelineTrack::new("V1 · Main Video", TimelineTrackKind::Video),
                TimelineTrack::new("A1 · Dialogue / Mic", TimelineTrackKind::Audio),
                TimelineTrack::new("A2 · Music / SFX", TimelineTrackKind::Audio),
            ],
        }
    }
}

impl TimelineSequence {
    pub fn frame_duration_secs(&self) -> f64 {
        1.0 / self.fps.clamp(1, 120) as f64
    }

    pub fn step_frames(&mut self, delta_frames: i64) {
        let dt = delta_frames as f64 * self.frame_duration_secs();
        self.playhead_secs = (self.playhead_secs + dt).max(0.0);
    }

    pub fn total_duration_secs(&self) -> f64 {
        self.tracks
            .iter()
            .flat_map(|t| t.clips.iter())
            .map(|c| c.end_secs())
            .fold(0.0_f64, f64::max)
    }

    pub fn add_track(&mut self, kind: TimelineTrackKind) {
        let count = self.tracks.iter().filter(|t| t.kind == kind).count() + 1;
        let name = format!("{}{}", kind.prefix(), count);
        let tr = TimelineTrack::new(name, kind);
        match kind {
            TimelineTrackKind::Graphics | TimelineTrackKind::Adjustment => self.tracks.insert(0, tr),
            TimelineTrackKind::Video => {
                let first_audio = self
                    .tracks
                    .iter()
                    .position(|t| t.kind == TimelineTrackKind::Audio)
                    .unwrap_or(self.tracks.len());
                self.tracks.insert(first_audio, tr);
            }
            TimelineTrackKind::Audio => self.tracks.push(tr),
        }
    }

    /// Snap a candidate timeline time to playhead, In/Out markers, or clip edges within `threshold_secs`
    pub fn snap_time(&self, candidate: f64, ignore_clip: Option<Uuid>, threshold_secs: f64) -> f64 {
        if !self.snapping {
            return candidate.max(0.0);
        }
        let mut best = candidate.max(0.0);
        let mut best_dist = threshold_secs;

        let mut try_snap = |target: f64| {
            let d = (candidate - target).abs();
            if d < best_dist {
                best_dist = d;
                best = target.max(0.0);
            }
        };

        try_snap(0.0);
        try_snap(self.playhead_secs);
        if let Some(t) = self.in_point_secs {
            try_snap(t);
        }
        if let Some(t) = self.out_point_secs {
            try_snap(t);
        }
        for tr in &self.tracks {
            for c in &tr.clips {
                if Some(c.id) == ignore_clip {
                    continue;
                }
                try_snap(c.start_secs);
                try_snap(c.end_secs());
            }
        }
        best
    }

    /// Blade / Split a clip at exact `split_secs`, returning the new right-hand clip ID
    pub fn split_clip_at(
        &mut self,
        track_idx: usize,
        clip_id: Uuid,
        split_secs: f64,
    ) -> Option<Uuid> {
        let min_len = self.frame_duration_secs() * 2.0;
        let track = self.tracks.get_mut(track_idx)?;
        if track.locked {
            return None;
        }
        let idx = track.clips.iter().position(|c| c.id == clip_id)?;
        let clip = &track.clips[idx];
        if split_secs <= clip.start_secs + min_len || split_secs >= clip.end_secs() - min_len {
            return None;
        }
        let left_dur = split_secs - clip.start_secs;
        let right_dur = clip.duration_secs - left_dur;
        let source_split = clip.source_in_secs + left_dur * clip.speed.max(0.1) as f64;

        let mut right = clip.clone();
        right.id = Uuid::new_v4();
        right.start_secs = split_secs;
        right.duration_secs = right_dur;
        right.source_in_secs = source_split;
        right.fade_in_secs = 0.0;
        right.transition_in = None;
        for kt in &mut right.keyframe_tracks {
            kt.keyframes.retain(|k| k.time_secs >= left_dur);
            for k in &mut kt.keyframes {
                k.time_secs -= left_dur;
            }
        }
        let right_id = right.id;

        let left = &mut track.clips[idx];
        left.duration_secs = left_dur;
        left.source_out_secs = source_split;
        left.fade_out_secs = 0.0;
        left.transition_out = None;
        for kt in &mut left.keyframe_tracks {
            kt.keyframes.retain(|k| k.time_secs <= left_dur);
        }

        track.clips.insert(idx + 1, right);
        Some(right_id)
    }

    /// Delete a clip; when `ripple` is true, pull all downstream clips on that track left to close the gap
    pub fn delete_clip(&mut self, track_idx: usize, clip_id: Uuid, ripple: bool) -> bool {
        let Some(track) = self.tracks.get_mut(track_idx) else {
            return false;
        };
        if track.locked {
            return false;
        }
        let Some(pos) = track.clips.iter().position(|c| c.id == clip_id) else {
            return false;
        };
        let removed = track.clips.remove(pos);
        if ripple {
            let cut_end = removed.end_secs();
            let gap = removed.duration_secs;
            for c in &mut track.clips {
                if c.start_secs >= cut_end - 1e-4 {
                    c.start_secs = (c.start_secs - gap).max(0.0);
                }
            }
        }
        true
    }

    /// Roll edit: shift the shared boundary between two adjacent clips by `delta_secs`
    pub fn roll_edit(
        &mut self,
        track_idx: usize,
        left_id: Uuid,
        right_id: Uuid,
        delta_secs: f64,
    ) -> bool {
        let min_len = self.frame_duration_secs() * 2.0;
        let Some(track) = self.tracks.get_mut(track_idx) else {
            return false;
        };
        if track.locked {
            return false;
        }
        let Some(li) = track.clips.iter().position(|c| c.id == left_id) else {
            return false;
        };
        let Some(ri) = track.clips.iter().position(|c| c.id == right_id) else {
            return false;
        };
        if li == ri {
            return false;
        }
        let new_left_dur = track.clips[li].duration_secs + delta_secs;
        let new_right_dur = track.clips[ri].duration_secs - delta_secs;
        let new_right_in = track.clips[ri].source_in_secs + delta_secs * track.clips[ri].speed as f64;
        if new_left_dur < min_len || new_right_dur < min_len || new_right_in < 0.0 {
            return false;
        }
        track.clips[li].duration_secs = new_left_dur;
        track.clips[li].source_out_secs += delta_secs * track.clips[li].speed as f64;
        track.clips[ri].start_secs += delta_secs;
        track.clips[ri].duration_secs = new_right_dur;
        track.clips[ri].source_in_secs = new_right_in;
        true
    }

    /// Slip edit: shift `source_in` and `source_out` inside a fixed timeline slot
    pub fn slip_clip(&mut self, track_idx: usize, clip_id: Uuid, delta_secs: f64) -> bool {
        let Some(track) = self.tracks.get_mut(track_idx) else {
            return false;
        };
        if track.locked {
            return false;
        }
        let Some(clip) = track.clips.iter_mut().find(|c| c.id == clip_id) else {
            return false;
        };
        let new_in = (clip.source_in_secs + delta_secs).max(0.0);
        let applied = new_in - clip.source_in_secs;
        clip.source_in_secs = new_in;
        clip.source_out_secs = (clip.source_out_secs + applied).max(new_in + 0.05);
        true
    }

    /// Slide edit: move clip by `delta_secs` while keeping its duration constant and trimming neighbors
    pub fn slide_clip(&mut self, track_idx: usize, clip_id: Uuid, delta_secs: f64) -> bool {
        let min_len = self.frame_duration_secs() * 2.0;
        let Some(track) = self.tracks.get_mut(track_idx) else {
            return false;
        };
        if track.locked {
            return false;
        }
        track
            .clips
            .sort_by(|a, b| a.start_secs.total_cmp(&b.start_secs));
        let Some(idx) = track.clips.iter().position(|c| c.id == clip_id) else {
            return false;
        };
        let new_start = (track.clips[idx].start_secs + delta_secs).max(0.0);
        let actual_delta = new_start - track.clips[idx].start_secs;
        if idx > 0 {
            let prev_dur = track.clips[idx - 1].duration_secs + actual_delta;
            if prev_dur < min_len {
                return false;
            }
            track.clips[idx - 1].duration_secs = prev_dur;
            track.clips[idx - 1].source_out_secs += actual_delta;
        }
        if idx + 1 < track.clips.len() {
            let next_dur = track.clips[idx + 1].duration_secs - actual_delta;
            if next_dur < min_len {
                return false;
            }
            track.clips[idx + 1].start_secs += actual_delta;
            track.clips[idx + 1].duration_secs = next_dur;
            track.clips[idx + 1].source_in_secs =
                (track.clips[idx + 1].source_in_secs + actual_delta).max(0.0);
        }
        track.clips[idx].start_secs = new_start;
        true
    }

    pub fn duplicate_clip(&mut self, track_idx: usize, clip_id: Uuid) -> Option<Uuid> {
        let track = self.tracks.get_mut(track_idx)?;
        if track.locked {
            return None;
        }
        let clip = track.clips.iter().find(|c| c.id == clip_id)?.clone();
        let mut copy = clip.clone();
        copy.id = Uuid::new_v4();
        copy.start_secs = clip.end_secs();
        copy.name = format!("{} (Copy)", clip.name);
        let id = copy.id;
        track.clips.push(copy);
        Some(id)
    }

    /// Find the topmost visible Video/Graphics clip active at `playhead_secs`
    pub fn active_video_clip_at(&self, time_secs: f64) -> Option<(usize, &TimelineClip)> {
        for (ti, tr) in self.tracks.iter().enumerate() {
            if tr.hidden || tr.kind == TimelineTrackKind::Audio {
                continue;
            }
            for c in &tr.clips {
                if !c.disabled && time_secs >= c.start_secs && time_secs < c.end_secs() {
                    return Some((ti, c));
                }
            }
        }
        None
    }
}

/// Format seconds into frame-accurate SMPTE `HH:MM:SS:FF` timecode
pub fn format_smpte_timecode(secs: f64, fps: u32) -> String {
    let fps = fps.clamp(1, 120) as u64;
    let total_frames = (secs.max(0.0) * fps as f64).round() as u64;
    let ff = total_frames % fps;
    let total_secs = total_frames / fps;
    let ss = total_secs % 60;
    let mm = (total_secs / 60) % 60;
    let hh = total_secs / 3600;
    format!("{hh:02}:{mm:02}:{ss:02}:{ff:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_bin_video(name: &str, dur: f64) -> MediaBinItem {
        MediaBinItem {
            id: Uuid::new_v4(),
            name: name.into(),
            folder: "Imported".into(),
            path: "/tmp/sample.mp4".into(),
            kind: MediaKind::Video,
            duration_secs: dur,
            width: 1920,
            height: 1080,
            fps: 30.0,
            audio_channels: 2,
            proxy_path: None,
            missing: false,
            waveform_peaks: vec![0.2, 0.8, 0.5],
            origin: "Imported".into(),
        }
    }

    #[test]
    fn timeline_blade_split_ripple_delete_roll_slip_work() {
        let mut seq = TimelineSequence::default();
        let v1 = 2; // V1 · Main Video
        let item = sample_bin_video("Interview.mp4", 10.0);
        let clip = TimelineClip::from_bin_item(&item, 0.0, [66, 134, 212]);
        let id_a = clip.id;
        seq.tracks[v1].clips.push(clip);

        // 1. Blade split at 4.0s -> [0..4] and [4..10]
        let id_b = seq.split_clip_at(v1, id_a, 4.0).expect("blade split");
        assert_eq!(seq.tracks[v1].clips.len(), 2);
        assert!((seq.tracks[v1].clips[0].duration_secs - 4.0).abs() < 1e-4);
        assert!((seq.tracks[v1].clips[1].start_secs - 4.0).abs() < 1e-4);
        assert!((seq.tracks[v1].clips[1].source_in_secs - 4.0).abs() < 1e-4);

        // 2. Roll edit +1.0s -> [0..5] and [5..10]
        assert!(seq.roll_edit(v1, id_a, id_b, 1.0));
        assert!((seq.tracks[v1].clips[0].duration_secs - 5.0).abs() < 1e-4);
        assert!((seq.tracks[v1].clips[1].start_secs - 5.0).abs() < 1e-4);

        // 3. Slip clip B by +0.5s (timeline start/dur unchanged, source_in advances)
        assert!(seq.slip_clip(v1, id_b, 0.5));
        assert!((seq.tracks[v1].clips[1].start_secs - 5.0).abs() < 1e-4);
        assert!((seq.tracks[v1].clips[1].source_in_secs - 5.5).abs() < 1e-4);

        // 4. Ripple delete clip A -> clip B snaps to 0.0s!
        assert!(seq.delete_clip(v1, id_a, true));
        assert_eq!(seq.tracks[v1].clips.len(), 1);
        assert!((seq.tracks[v1].clips[0].start_secs - 0.0).abs() < 1e-4);
    }

    #[test]
    fn keyframe_linear_ease_and_bezier_interpolation_accuracy() {
        let mut tr = KeyframeTrack {
            property: AnimatableProperty::Opacity,
            keyframes: Vec::new(),
        };
        tr.upsert(0.0, 0.0, KeyframeInterpolation::Linear);
        tr.upsert(2.0, 1.0, KeyframeInterpolation::Linear);
        assert!((tr.evaluate(1.0).unwrap() - 0.5).abs() < 1e-4);

        let mut ease_tr = KeyframeTrack {
            property: AnimatableProperty::Scale,
            keyframes: Vec::new(),
        };
        ease_tr.upsert(
            0.0,
            1.0,
            KeyframeInterpolation::Bezier {
                cp1: [0.42, 0.0],
                cp2: [0.58, 1.0],
            },
        );
        ease_tr.upsert(1.0, 2.0, KeyframeInterpolation::Linear);
        let mid = ease_tr.evaluate(0.5).unwrap();
        assert!((mid - 1.5).abs() < 0.05, "symmetric ease-in-out midpoint should be ~1.5, got {mid}");
    }

    #[test]
    fn timecode_formatting_is_frame_accurate() {
        assert_eq!(format_smpte_timecode(0.0, 30), "00:00:00:00");
        assert_eq!(format_smpte_timecode(61.5, 30), "00:01:01:15");
        assert_eq!(format_smpte_timecode(3661.0, 25), "01:01:01:00");
    }
}
