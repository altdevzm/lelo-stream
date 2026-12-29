use anyhow::{Context, Result};
use parking_lot::RwLock;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportContainer {
    Mp4,
    Mov,
    Mkv,
    WebM,
    Wav,
    Flac,
}

impl ExportContainer {
    pub fn all() -> &'static [Self] {
        &[Self::Mp4, Self::Mov, Self::Mkv, Self::WebM, Self::Wav, Self::Flac]
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Mp4 => "MP4 (.mp4)",
            Self::Mov => "QuickTime (.mov)",
            Self::Mkv => "Matroska (.mkv)",
            Self::WebM => "WebM (.webm)",
            Self::Wav => "WAV Audio (.wav)",
            Self::Flac => "FLAC Lossless (.flac)",
        }
    }
    pub fn ext(self) -> &'static str {
        match self {
            Self::Mp4 => "mp4",
            Self::Mov => "mov",
            Self::Mkv => "mkv",
            Self::WebM => "webm",
            Self::Wav => "wav",
            Self::Flac => "flac",
        }
    }
    pub fn is_audio_only(self) -> bool {
        matches!(self, Self::Wav | Self::Flac)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportVideoCodec {
    H264,
    H265,
    Vp9,
    Av1,
    ProRes,
    AudioOnly,
}

impl ExportVideoCodec {
    pub fn all() -> &'static [Self] {
        &[Self::H264, Self::H265, Self::Vp9, Self::Av1, Self::ProRes, Self::AudioOnly]
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::H264 => "H.264 (libx264)",
            Self::H265 => "H.265 / HEVC (libx265)",
            Self::Vp9 => "VP9 (WebM)",
            Self::Av1 => "AV1 (libsvtav1 / libaom)",
            Self::ProRes => "ProRes 422 (prores_ks)",
            Self::AudioOnly => "Audio Only (No Video)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportAspectPreset {
    Landscape1080p,
    Landscape720p,
    Landscape4K,
    Vertical9x16,
    Square1x1,
}

impl ExportAspectPreset {
    pub fn all() -> &'static [Self] {
        &[
            Self::Landscape1080p,
            Self::Landscape720p,
            Self::Landscape4K,
            Self::Vertical9x16,
            Self::Square1x1,
        ]
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Landscape1080p => "16:9 Full HD (1920×1080)",
            Self::Landscape720p => "16:9 HD (1280×720)",
            Self::Landscape4K => "16:9 UHD 4K (3840×2160)",
            Self::Vertical9x16 => "9:16 Social Vertical (1080×1920)",
            Self::Square1x1 => "1:1 Social Square (1080×1080)",
        }
    }
    pub fn dimensions(self) -> (u32, u32) {
        match self {
            Self::Landscape1080p => (1920, 1080),
            Self::Landscape720p => (1280, 720),
            Self::Landscape4K => (3840, 2160),
            Self::Vertical9x16 => (1080, 1920),
            Self::Square1x1 => (1080, 1080),
        }
    }
}

#[derive(Debug, Clone)]
pub struct RenderClipSpec {
    pub source_path: PathBuf,
    pub source_in_secs: f64,
    pub duration_secs: f64,
    pub speed: f32,
    pub volume: f32,
}

#[derive(Debug, Clone)]
pub struct RenderJobSpec {
    pub id: Uuid,
    pub name: String,
    pub output_path: PathBuf,
    pub container: ExportContainer,
    pub video_codec: ExportVideoCodec,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub video_bitrate_kbps: u32,
    pub audio_bitrate_kbps: u32,
    pub clips: Vec<RenderClipSpec>,
    pub color_grade_lut_path: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum RenderJobStatus {
    Queued,
    Rendering { progress: f32, eta_secs: f64 },
    Validating,
    Completed { file_size_bytes: u64, probe_summary: String },
    Cancelled,
    Failed(String),
}

#[derive(Debug, Clone)]
pub struct RenderJobState {
    pub spec: RenderJobSpec,
    pub status: RenderJobStatus,
    pub logs: Vec<String>,
}

/// Non-blocking Background Offline Export & Render Queue Engine.
/// Runs completely outside the GUI thread, validates every output via `ffprobe`,
/// and automatically throttles CPU threads whenever a live broadcast is ON AIR.
pub struct RenderQueueEngine {
    stop: Arc<AtomicBool>,
    live_broadcast_active: Arc<AtomicBool>,
    cancel_active_job: Arc<AtomicBool>,
    jobs: Arc<RwLock<Vec<RenderJobState>>>,
    _worker: Option<JoinHandle<()>>,
}

impl Default for RenderQueueEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl RenderQueueEngine {
    pub fn new() -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let live_broadcast_active = Arc::new(AtomicBool::new(false));
        let cancel_active_job = Arc::new(AtomicBool::new(false));
        let jobs = Arc::new(RwLock::new(Vec::<RenderJobState>::new()));

        let stop_t = stop.clone();
        let live_t = live_broadcast_active.clone();
        let cancel_t = cancel_active_job.clone();
        let jobs_t = jobs.clone();

        let worker = thread::Builder::new()
            .name("wc-render-queue".into())
            .spawn(move || {
                render_worker_loop(stop_t, live_t, cancel_t, jobs_t);
            })
            .ok();

        Self {
            stop,
            live_broadcast_active,
            cancel_active_job,
            jobs,
            _worker: worker,
        }
    }

    pub fn set_live_broadcast_active(&self, active: bool) {
        self.live_broadcast_active.store(active, Ordering::Relaxed);
    }

    pub fn enqueue(&self, spec: RenderJobSpec) -> Uuid {
        let id = spec.id;
        self.jobs.write().push(RenderJobState {
            spec,
            status: RenderJobStatus::Queued,
            logs: vec!["Queued for background export".into()],
        });
        id
    }

    pub fn jobs_snapshot(&self) -> Vec<RenderJobState> {
        self.jobs.read().clone()
    }

    /// Returns active rendering progress (0.0..1.0) if a job is currently exporting
    pub fn active_progress(&self) -> Option<(String, f32)> {
        self.jobs.read().iter().find_map(|j| match j.status {
            RenderJobStatus::Rendering { progress, .. } => Some((j.spec.name.clone(), progress)),
            RenderJobStatus::Validating => Some((j.spec.name.clone(), 0.99)),
            _ => None,
        })
    }

    pub fn cancel_job(&self, job_id: Uuid) {
        let mut list = self.jobs.write();
        if let Some(j) = list.iter_mut().find(|j| j.spec.id == job_id) {
            match j.status {
                RenderJobStatus::Queued => {
                    j.status = RenderJobStatus::Cancelled;
                    j.logs.push("Cancelled while queued".into());
                }
                RenderJobStatus::Rendering { .. } => {
                    self.cancel_active_job.store(true, Ordering::Relaxed);
                }
                _ => {}
            }
        }
    }

    pub fn retry_job(&self, job_id: Uuid) {
        let mut list = self.jobs.write();
        if let Some(j) = list.iter_mut().find(|j| j.spec.id == job_id) {
            if matches!(j.status, RenderJobStatus::Failed(_) | RenderJobStatus::Cancelled) {
                j.status = RenderJobStatus::Queued;
                j.logs.push("Re-queued for retry".into());
            }
        }
    }

    pub fn clear_finished(&self) {
        self.jobs.write().retain(|j| {
            matches!(
                j.status,
                RenderJobStatus::Queued
                    | RenderJobStatus::Rendering { .. }
                    | RenderJobStatus::Validating
            )
        });
    }
}

impl Drop for RenderQueueEngine {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.cancel_active_job.store(true, Ordering::Relaxed);
    }
}

fn render_worker_loop(
    stop: Arc<AtomicBool>,
    live_broadcast_active: Arc<AtomicBool>,
    cancel_active_job: Arc<AtomicBool>,
    jobs: Arc<RwLock<Vec<RenderJobState>>>,
) {
    while !stop.load(Ordering::Relaxed) {
        let next_spec = {
            let mut list = jobs.write();
            let mut found = None;
            for j in list.iter_mut() {
                if matches!(j.status, RenderJobStatus::Queued) {
                    j.status = RenderJobStatus::Rendering {
                        progress: 0.0,
                        eta_secs: 0.0,
                    };
                    j.logs.push("Started FFmpeg background render".into());
                    found = Some(j.spec.clone());
                    break;
                }
            }
            found
        };

        let Some(spec) = next_spec else {
            thread::sleep(Duration::from_millis(120));
            continue;
        };

        cancel_active_job.store(false, Ordering::Relaxed);
        let throttle = live_broadcast_active.load(Ordering::Relaxed);
        let result = execute_render_job(&spec, throttle, &cancel_active_job, &jobs);

        let mut list = jobs.write();
        if let Some(j) = list.iter_mut().find(|j| j.spec.id == spec.id) {
            match result {
                Ok((bytes, summary)) => {
                    j.status = RenderJobStatus::Completed {
                        file_size_bytes: bytes,
                        probe_summary: summary.clone(),
                    };
                    j.logs.push(format!("Verified via ffprobe: {summary} ({bytes} bytes)"));
                }
                Err(e) => {
                    if cancel_active_job.load(Ordering::Relaxed) {
                        j.status = RenderJobStatus::Cancelled;
                        j.logs.push("Export cancelled by user".into());
                    } else {
                        j.status = RenderJobStatus::Failed(e.to_string());
                        j.logs.push(format!("Render failed: {e}"));
                    }
                }
            }
        }
    }
}

fn execute_render_job(
    spec: &RenderJobSpec,
    throttle_for_broadcast: bool,
    cancel_flag: &Arc<AtomicBool>,
    jobs: &Arc<RwLock<Vec<RenderJobState>>>,
) -> Result<(u64, String)> {
    if spec.clips.is_empty() {
        anyhow::bail!("Timeline has no clips to export");
    }
    if let Some(parent) = spec.output_path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let total_dur_secs: f64 = spec.clips.iter().map(|c| c.duration_secs.max(0.1)).sum();
    let audio_only =
        spec.container.is_audio_only() || spec.video_codec == ExportVideoCodec::AudioOnly;

    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-hide_banner", "-loglevel", "error", "-y", "-progress", "pipe:1"]);

    // Broadcast priority protection: restrict offline export threads while live broadcast is ON AIR!
    if throttle_for_broadcast {
        cmd.args(["-threads", "2"]);
    }

    for clip in &spec.clips {
        if !clip.source_path.exists() {
            anyhow::bail!("Missing source clip: {}", clip.source_path.display());
        }
        if clip.source_in_secs > 0.01 {
            cmd.args(["-ss", &format!("{:.3}", clip.source_in_secs)]);
        }
        cmd.args(["-t", &format!("{:.3}", clip.duration_secs.max(0.1))]);
        cmd.arg("-i").arg(&clip.source_path);
    }

    // Build filter_complex to normalize resolution/aspect ratio & concatenate all timeline clips cleanly
    let n = spec.clips.len();
    let mut fc = String::new();
    if audio_only {
        for i in 0..n {
            let vol = spec.clips[i].volume.clamp(0.0, 2.0);
            fc.push_str(&format!("[{i}:a]volume={vol:.3},aresample=48000[a{i}];"));
        }
        for i in 0..n {
            fc.push_str(&format!("[a{i}]"));
        }
        fc.push_str(&format!("concat=n={n}:v=0:a=1[outa]"));
        cmd.args(["-filter_complex", &fc, "-map", "[outa]", "-vn"]);
    } else {
        let w = spec.width.max(160);
        let h = spec.height.max(90);
        let fps = spec.fps.clamp(1, 120);
        for i in 0..n {
            fc.push_str(&format!(
                "[{i}:v]scale={w}:{h}:force_original_aspect_ratio=decrease,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2,fps={fps},format=yuv420p[v{i}];"
            ));
        }
        for i in 0..n {
            fc.push_str(&format!("[v{i}]"));
        }
        if let Some(lut_path) = &spec.color_grade_lut_path {
            let escaped = lut_path.to_string_lossy().replace('\'', "\\'");
            fc.push_str(&format!("concat=n={n}:v=1:a=0[vcat];[vcat]lut3d='{escaped}'[outv]"));
        } else {
            fc.push_str(&format!("concat=n={n}:v=1:a=0[outv]"));
        }
        cmd.args(["-filter_complex", &fc, "-map", "[outv]", "-map", "0:a?"]);

        match spec.video_codec {
            ExportVideoCodec::H264 => {
                cmd.args([
                    "-c:v",
                    "libx264",
                    "-preset",
                    if throttle_for_broadcast { "veryfast" } else { "medium" },
                    "-b:v",
                    &format!("{}k", spec.video_bitrate_kbps.max(400)),
                    "-pix_fmt",
                    "yuv420p",
                ]);
            }
            ExportVideoCodec::H265 => {
                cmd.args([
                    "-c:v",
                    "libx265",
                    "-b:v",
                    &format!("{}k", spec.video_bitrate_kbps.max(400)),
                ]);
            }
            ExportVideoCodec::Vp9 => {
                cmd.args([
                    "-c:v",
                    "libvpx-vp9",
                    "-b:v",
                    &format!("{}k", spec.video_bitrate_kbps.max(400)),
                ]);
            }
            ExportVideoCodec::Av1 => {
                cmd.args([
                    "-c:v",
                    "libsvtav1",
                    "-b:v",
                    &format!("{}k", spec.video_bitrate_kbps.max(400)),
                ]);
            }
            ExportVideoCodec::ProRes => {
                cmd.args(["-c:v", "prores_ks", "-profile:v", "2"]);
            }
            ExportVideoCodec::AudioOnly => {}
        }
    }

    match spec.container {
        ExportContainer::Wav => {
            cmd.args(["-c:a", "pcm_s24le", "-ar", "48000", "-ac", "2"]);
        }
        ExportContainer::Flac => {
            cmd.args(["-c:a", "flac", "-ar", "48000", "-ac", "2"]);
        }
        ExportContainer::WebM => {
            cmd.args(["-c:a", "libopus", "-b:a", &format!("{}k", spec.audio_bitrate_kbps.max(96))]);
        }
        ExportContainer::Mp4 | ExportContainer::Mov => {
            cmd.args([
                "-c:a",
                "aac",
                "-b:a",
                &format!("{}k", spec.audio_bitrate_kbps.max(96)),
                "-movflags",
                "+faststart",
            ]);
        }
        ExportContainer::Mkv => {
            cmd.args(["-c:a", "aac", "-b:a", &format!("{}k", spec.audio_bitrate_kbps.max(96))]);
        }
    }

    cmd.arg(&spec.output_path);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = cmd.spawn().context("Failed to spawn FFmpeg export process")?;
    let started = Instant::now();

    if let Some(stdout) = child.stdout.take() {
        let reader = BufReader::new(stdout);
        for line in reader.lines().map_while(Result::ok) {
            if cancel_flag.load(Ordering::Relaxed) {
                let _ = child.kill();
                let _ = child.wait();
                anyhow::bail!("Cancelled");
            }
            if let Some(us_str) = line.strip_prefix("out_time_us=") {
                if let Ok(us) = us_str.trim().parse::<u64>() {
                    let cur_secs = us as f64 / 1_000_000.0;
                    let prog = (cur_secs / total_dur_secs.max(0.1)).clamp(0.0, 0.98) as f32;
                    let elapsed = started.elapsed().as_secs_f64();
                    let eta = if prog > 0.02 {
                        (elapsed / prog as f64 - elapsed).max(0.0)
                    } else {
                        0.0
                    };
                    let mut list = jobs.write();
                    if let Some(j) = list.iter_mut().find(|j| j.spec.id == spec.id) {
                        j.status = RenderJobStatus::Rendering {
                            progress: prog,
                            eta_secs: eta,
                        };
                    }
                }
            }
        }
    }

    let status = child.wait()?;
    if !status.success() {
        anyhow::bail!("FFmpeg export exited with status {status}");
    }

    // Post-export output validation via ffprobe
    {
        let mut list = jobs.write();
        if let Some(j) = list.iter_mut().find(|j| j.spec.id == spec.id) {
            j.status = RenderJobStatus::Validating;
        }
    }
    let meta = std::fs::metadata(&spec.output_path)
        .with_context(|| format!("Exported file missing: {}", spec.output_path.display()))?;
    if meta.len() < 256 {
        anyhow::bail!("Exported file is unexpectedly small ({} bytes)", meta.len());
    }
    let summary = validate_export_with_ffprobe(&spec.output_path)?;
    Ok((meta.len(), summary))
}

fn validate_export_with_ffprobe(path: &Path) -> Result<String> {
    let out = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "stream=codec_name,width,height,sample_rate",
            "-of",
            "csv=p=0",
        ])
        .arg(path)
        .output()
        .context("Failed to run ffprobe validation")?;
    if !out.status.success() {
        anyhow::bail!("ffprobe validation failed on exported file");
    }
    let txt = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" | ");
    if txt.is_empty() {
        anyhow::bail!("ffprobe found no valid media streams in exported file");
    }
    Ok(txt)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_queue_exports_and_validates_real_mp4_from_timeline() {
        let clip_a = std::env::temp_dir().join(format!("wc_rq_a_{}.mp4", Uuid::new_v4()));
        let clip_b = std::env::temp_dir().join(format!("wc_rq_b_{}.mp4", Uuid::new_v4()));
        let out_mp4 = std::env::temp_dir().join(format!("wc_rq_out_{}.mp4", Uuid::new_v4()));

        for (p, color) in [(&clip_a, "blue"), (&clip_b, "red")] {
            let ok = Command::new("ffmpeg")
                .args([
                    "-hide_banner",
                    "-loglevel",
                    "error",
                    "-y",
                    "-f",
                    "lavfi",
                    "-i",
                    &format!("color=c={color}:s=320x180:r=25:d=0.6"),
                    "-f",
                    "lavfi",
                    "-i",
                    "sine=frequency=440:sample_rate=48000:duration=0.6",
                    "-c:v",
                    "libx264",
                    "-c:a",
                    "aac",
                    "-shortest",
                ])
                .arg(p)
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            assert!(ok, "test clip generation failed");
        }

        let queue = RenderQueueEngine::new();
        let job_id = queue.enqueue(RenderJobSpec {
            id: Uuid::new_v4(),
            name: "Timeline Highlight Export".into(),
            output_path: out_mp4.clone(),
            container: ExportContainer::Mp4,
            video_codec: ExportVideoCodec::H264,
            width: 320,
            height: 180,
            fps: 25,
            video_bitrate_kbps: 800,
            audio_bitrate_kbps: 128,
            clips: vec![
                RenderClipSpec {
                    source_path: clip_a.clone(),
                    source_in_secs: 0.0,
                    duration_secs: 0.5,
                    speed: 1.0,
                    volume: 1.0,
                },
                RenderClipSpec {
                    source_path: clip_b.clone(),
                    source_in_secs: 0.0,
                    duration_secs: 0.5,
                    speed: 1.0,
                    volume: 1.0,
                },
            ],
            color_grade_lut_path: None,
        });

        let deadline = Instant::now() + Duration::from_secs(15);
        let mut final_status = RenderJobStatus::Queued;
        while Instant::now() < deadline {
            if let Some(j) = queue.jobs_snapshot().into_iter().find(|j| j.spec.id == job_id) {
                final_status = j.status;
                if matches!(
                    final_status,
                    RenderJobStatus::Completed { .. } | RenderJobStatus::Failed(_)
                ) {
                    break;
                }
            }
            thread::sleep(Duration::from_millis(80));
        }

        let _ = std::fs::remove_file(&clip_a);
        let _ = std::fs::remove_file(&clip_b);
        let _ = std::fs::remove_file(&out_mp4);

        match final_status {
            RenderJobStatus::Completed {
                file_size_bytes,
                probe_summary,
            } => {
                assert!(file_size_bytes > 2000, "exported MP4 too small: {file_size_bytes}");
                assert!(
                    probe_summary.contains("h264") && probe_summary.contains("320,180"),
                    "unexpected ffprobe validation summary: {probe_summary}"
                );
            }
            other => panic!("expected Completed render job, got {other:?}"),
        }
    }
}
