use crate::distributor::{SharedEncoderHub, SharedHubStats};
use anyhow::{Context, Result};
use chrono::Local;
use crossbeam_channel::{Receiver, Sender, bounded};
use parking_lot::RwLock;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use uuid::Uuid;
use wc_core::{DestinationKind, EncoderPreset, FileNamingMode, OutputDestination};

/// Probe host FFmpeg for available software & GPU hardware video encoders
/// (Linux VAAPI / QSV / NVENC, macOS VideoToolbox, Windows NVENC / QSV / AMF)
fn probe_hw_encoder_works(enc: &str) -> bool {
    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-hide_banner", "-loglevel", "error"]);
    if enc.ends_with("_vaapi") {
        if !Path::new("/dev/dri/renderD128").exists() {
            return false;
        }
        cmd.args([
            "-vaapi_device",
            "/dev/dri/renderD128",
            "-f",
            "lavfi",
            "-i",
            "color=c=black:s=320x180:r=15:d=0.1",
            "-vf",
            "format=nv12,hwupload",
        ]);
    } else {
        cmd.args([
            "-f",
            "lavfi",
            "-i",
            "color=c=black:s=320x180:r=15:d=0.1",
            "-pix_fmt",
            "yuv420p",
        ]);
    }
    cmd.args(["-frames:v", "1", "-c:v", enc, "-f", "null", "-"])
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    cmd.status().map(|s| s.success()).unwrap_or(false)
}

pub fn detect_available_hw_encoders() -> Vec<String> {
    let mut found = Vec::new();
    let has_dri = Path::new("/dev/dri/renderD128").exists();
    if let Ok(out) = Command::new("ffmpeg")
        .args(["-hide_banner", "-encoders"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
    {
        if out.status.success() {
            let txt = String::from_utf8_lossy(&out.stdout);
            for enc in [
                "libx264",
                "libx265",
                "h264_vaapi",
                "hevc_vaapi",
                "h264_qsv",
                "h264_nvenc",
                "h264_amf",
                "h264_videotoolbox",
                "prores_ks",
            ] {
                if txt.contains(&format!(" {enc} ")) {
                    let is_hw = enc.ends_with("_vaapi")
                        || enc.ends_with("_qsv")
                        || enc.ends_with("_nvenc")
                        || enc.ends_with("_amf")
                        || enc.ends_with("_videotoolbox");
                    if is_hw {
                        if (enc.ends_with("_vaapi") || enc.ends_with("_qsv"))
                            && cfg!(target_os = "linux")
                            && !has_dri
                        {
                            continue;
                        }
                        // Actually test-encode 1 frame so stripped drivers (e.g. Fedora Mesa without H.264 VAAPI)
                        // are never falsely selected and silently break live streaming!
                        if !probe_hw_encoder_works(enc) {
                            continue;
                        }
                    }
                    found.push(enc.to_string());
                }
            }
        }
    }
    if found.is_empty() {
        found.push("libx264".into());
    }
    found
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutputStateKind {
    Stopped,
    Starting,
    Live,
    Reconnecting,
    Error(String),
}

#[derive(Debug, Clone)]
pub struct DestinationTelemetry {
    pub destination_id: Uuid,
    pub name: String,
    pub kind: DestinationKind,
    pub state: OutputStateKind,
    pub elapsed_secs: f64,
    pub bitrate_kbps: f32,
    pub fps: f32,
    pub frames_encoded: u64,
    pub dropped_frames: u64,
    pub queue_depth: usize,
    pub output_target: String,
}

struct ActivePipeline {
    stop: Arc<AtomicBool>,
    video_tx: Sender<Arc<Vec<u8>>>,
    telemetry: Arc<RwLock<DestinationTelemetry>>,
    _handle: Option<JoinHandle<()>>,
}

/// Manages real simultaneous recording, RTMP/SRT streaming (via SharedEncoderHub encode-once fan-out),
/// Virtual Camera & Snapshots.
pub struct OutputEngine {
    shared_hub: SharedEncoderHub,
    pipelines: RwLock<HashMap<Uuid, ActivePipeline>>,
    stream_started_at: RwLock<Option<Instant>>,
    record_started_at: RwLock<Option<Instant>>,
}

impl Default for OutputEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl OutputEngine {
    pub fn new() -> Self {
        Self {
            shared_hub: SharedEncoderHub::new(),
            pipelines: RwLock::new(HashMap::new()),
            stream_started_at: RwLock::new(None),
            record_started_at: RwLock::new(None),
        }
    }

    pub fn hub_stats(&self) -> SharedHubStats {
        self.shared_hub.stats()
    }

    pub fn is_streaming(&self) -> bool {
        self.stream_started_at.read().is_some()
    }

    pub fn is_recording(&self) -> bool {
        self.record_started_at.read().is_some()
    }

    pub fn stream_elapsed_secs(&self) -> f64 {
        self.stream_started_at
            .read()
            .map(|t| t.elapsed().as_secs_f64())
            .unwrap_or(0.0)
    }

    pub fn record_elapsed_secs(&self) -> f64 {
        self.record_started_at
            .read()
            .map(|t| t.elapsed().as_secs_f64())
            .unwrap_or(0.0)
    }

    /// Start all enabled network streaming destinations simultaneously
    pub fn start_streaming(
        &self,
        destinations: &[OutputDestination],
        presets: &[EncoderPreset],
        canvas_w: u32,
        canvas_h: u32,
        canvas_fps: u32,
        audio_rx_factory: impl Fn() -> Receiver<Vec<i16>>,
    ) -> Result<usize> {
        let mut started = 0usize;
        for dest in destinations {
            if dest.enabled && dest.kind.is_network_stream() {
                let preset = presets
                    .iter()
                    .find(|p| p.id == dest.encoder_preset_id)
                    .cloned()
                    .unwrap_or_else(|| default_fallback_preset(canvas_w, canvas_h, canvas_fps));
                self.start_destination(
                    dest.clone(),
                    preset,
                    canvas_w,
                    canvas_h,
                    canvas_fps,
                    audio_rx_factory(),
                )?;
                started += 1;
            }
        }
        if started > 0 {
            *self.stream_started_at.write() = Some(Instant::now());
        }
        Ok(started)
    }

    pub fn stop_streaming(&self) {
        self.shared_hub
            .remove_by_kind(|k| k.is_network_stream());
        let mut map = self.pipelines.write();
        let ids: Vec<Uuid> = map
            .iter()
            .filter(|(_, p)| p.telemetry.read().kind.is_network_stream())
            .map(|(id, _)| *id)
            .collect();
        for id in ids {
            if let Some(p) = map.remove(&id) {
                p.stop.store(true, Ordering::Relaxed);
            }
        }
        *self.stream_started_at.write() = None;
    }

    /// Start or reconnect ONE individual destination without interrupting other active broadcasts
    /// (e.g., if Facebook disconnects, YouTube continues uninterrupted while Facebook reconnects!)
    pub fn start_single_destination(
        &self,
        dest: &OutputDestination,
        presets: &[EncoderPreset],
        canvas_w: u32,
        canvas_h: u32,
        canvas_fps: u32,
        audio_rx: Receiver<Vec<i16>>,
    ) -> Result<String> {
        let preset = presets
            .iter()
            .find(|p| p.id == dest.encoder_preset_id)
            .cloned()
            .unwrap_or_else(|| default_fallback_preset(canvas_w, canvas_h, canvas_fps));
        let target = self.start_destination(
            dest.clone(),
            preset,
            canvas_w,
            canvas_h,
            canvas_fps,
            audio_rx,
        )?;
        if dest.kind.is_network_stream() && self.stream_started_at.read().is_none() {
            *self.stream_started_at.write() = Some(Instant::now());
        } else if dest.kind == DestinationKind::RecordToDisk && self.record_started_at.read().is_none() {
            *self.record_started_at.write() = Some(Instant::now());
        }
        Ok(target)
    }

    /// Stop ONE individual destination without disturbing any other active streams or recordings
    pub fn stop_single_destination(&self, dest_id: Uuid) {
        self.shared_hub.remove_destination(dest_id);
        let mut map = self.pipelines.write();
        if let Some(p) = map.remove(&dest_id) {
            p.stop.store(true, Ordering::Relaxed);
            drop(p.video_tx);
            if let Some(h) = p._handle {
                let _ = h.join();
            }
        }
        let any_stream = self.shared_hub.has_streaming()
            || map
                .values()
                .any(|p| p.telemetry.read().kind.is_network_stream());
        let any_record = self.shared_hub.has_recording()
            || map
                .values()
                .any(|p| p.telemetry.read().kind == DestinationKind::RecordToDisk);
        if !any_stream {
            *self.stream_started_at.write() = None;
        }
        if !any_record {
            *self.record_started_at.write() = None;
        }
    }

    pub fn destination_telemetry(&self, dest_id: Uuid) -> Option<DestinationTelemetry> {
        if let Some(t) = self.shared_hub.destination_telemetry(dest_id) {
            return Some(t);
        }
        self.pipelines
            .read()
            .get(&dest_id)
            .map(|p| p.telemetry.read().clone())
    }

    /// Start all enabled local Record-to-Disk destinations
    pub fn start_recording(
        &self,
        destinations: &[OutputDestination],
        presets: &[EncoderPreset],
        canvas_w: u32,
        canvas_h: u32,
        canvas_fps: u32,
        audio_rx_factory: impl Fn() -> Receiver<Vec<i16>>,
    ) -> Result<Vec<String>> {
        let mut paths = Vec::new();
        for dest in destinations {
            if dest.enabled && dest.kind == DestinationKind::RecordToDisk {
                let preset = presets
                    .iter()
                    .find(|p| p.id == dest.encoder_preset_id)
                    .cloned()
                    .unwrap_or_else(|| default_fallback_preset(canvas_w, canvas_h, canvas_fps));
                let target = self.start_destination(
                    dest.clone(),
                    preset,
                    canvas_w,
                    canvas_h,
                    canvas_fps,
                    audio_rx_factory(),
                )?;
                paths.push(target);
            }
        }
        if !paths.is_empty() {
            *self.record_started_at.write() = Some(Instant::now());
        }
        Ok(paths)
    }

    pub fn stop_recording(&self) {
        self.shared_hub
            .remove_by_kind(|k| k == DestinationKind::RecordToDisk);
        let mut map = self.pipelines.write();
        let ids: Vec<Uuid> = map
            .iter()
            .filter(|(_, p)| p.telemetry.read().kind == DestinationKind::RecordToDisk)
            .map(|(id, _)| *id)
            .collect();
        for id in ids {
            if let Some(p) = map.remove(&id) {
                p.stop.store(true, Ordering::Relaxed);
                drop(p.video_tx);
                if let Some(h) = p._handle {
                    let _ = h.join();
                }
            }
        }
        *self.record_started_at.write() = None;
    }

    /// Start Virtual Camera output to v4l2loopback device
    pub fn start_virtual_camera(
        &self,
        device: &str,
        width: u32,
        height: u32,
        fps: u32,
        flip_h: bool,
        audio_rx: Receiver<Vec<i16>>,
    ) -> Result<Uuid> {
        if !Path::new(device).exists() {
            anyhow::bail!(
                "Virtual camera device '{device}' does not exist. Load Linux v4l2loopback (e.g. `sudo modprobe v4l2loopback video_nr=10 card_label=LeloStreamVirtualCam`)."
            );
        }
        let id = Uuid::new_v4();
        let dest = OutputDestination {
            id,
            name: format!("Virtual Camera ({device})"),
            enabled: true,
            kind: DestinationKind::VirtualCamera,
            encoder_preset_id: String::new(),
            audio_track: 1,
            address: String::new(),
            stream_key: String::new(),
            user_agent: String::new(),
            username: String::new(),
            password: String::new(),
            srt_port: 0,
            srt_passphrase: String::new(),
            srt_stream_id: String::new(),
            srt_mode_listener: false,
            file_path: String::new(),
            file_naming: FileNamingMode::FilenameOnly,
            vcam_device: device.to_string(),
            vcam_flip_h: flip_h,
            stream_delay_secs: 0,
            live_captions: false,
            auto_reconnect: false,
        };
        let preset = default_fallback_preset(width, height, fps);
        self.start_destination(dest, preset, width, height, fps, audio_rx)?;
        Ok(id)
    }

    pub fn stop_virtual_camera(&self) {
        let mut map = self.pipelines.write();
        let ids: Vec<Uuid> = map
            .iter()
            .filter(|(_, p)| p.telemetry.read().kind == DestinationKind::VirtualCamera)
            .map(|(id, _)| *id)
            .collect();
        for id in ids {
            if let Some(p) = map.remove(&id) {
                p.stop.store(true, Ordering::Relaxed);
            }
        }
    }

    pub fn is_virtual_camera_running(&self) -> bool {
        self.pipelines
            .read()
            .values()
            .any(|p| p.telemetry.read().kind == DestinationKind::VirtualCamera)
    }

    /// Push a freshly composited Program RGBA frame to the SharedEncoderHub and Virtual Camera pipelines (non-blocking)
    pub fn push_program_frame(&self, rgba: Arc<Vec<u8>>) {
        self.shared_hub.push_program_frame(rgba.clone());
        let map = self.pipelines.read();
        for pipe in map.values() {
            if pipe.video_tx.try_send(rgba.clone()).is_err() {
                pipe.telemetry.write().dropped_frames += 1;
            }
        }
    }

    /// Save an instant PNG snapshot of the current Program output (Alt+C)
    pub fn save_snapshot(&self, rgba: &[u8], width: u32, height: u32, folder: &str) -> Result<PathBuf> {
        let dir = PathBuf::from(folder);
        std::fs::create_dir_all(&dir)?;
        let ts = Local::now().format("%Y%m%d_%H%M%S");
        let path = dir.join(format!("wirecast_snapshot_{ts}.png"));
        let img = image::RgbaImage::from_raw(width, height, rgba.to_vec())
            .context("Snapshot buffer size mismatch")?;
        img.save(&path)?;
        Ok(path)
    }

    pub fn telemetry_list(&self) -> Vec<DestinationTelemetry> {
        let mut out = self.shared_hub.telemetry_list();
        for p in self.pipelines.read().values() {
            out.push(p.telemetry.read().clone());
        }
        out
    }

    pub fn total_bitrate_kbps(&self) -> f32 {
        self.telemetry_list().iter().map(|t| t.bitrate_kbps).sum()
    }

    pub fn stop_all(&self) {
        self.shared_hub.stop_all();
        self.stop_streaming();
        self.stop_recording();
        self.stop_virtual_camera();
    }

    pub fn start_destination(
        &self,
        dest: OutputDestination,
        preset: EncoderPreset,
        canvas_w: u32,
        canvas_h: u32,
        canvas_fps: u32,
        audio_rx: Receiver<Vec<i16>>,
    ) -> Result<String> {
        // All RTMP/RTMPS/SRT streaming & Record-to-Disk destinations use SharedEncoderHub
        // so identical profiles encode ONCE and fan out zero-copy to independent bounded workers!
        if dest.kind != DestinationKind::VirtualCamera {
            return self.shared_hub.add_destination(
                dest,
                preset,
                canvas_w,
                canvas_h,
                canvas_fps,
                move || audio_rx,
            );
        }

        let output_target = resolve_output_target(&dest)?;
        let dest_id = dest.id;
        let stop = Arc::new(AtomicBool::new(false));
        let (video_tx, video_rx) = bounded::<Arc<Vec<u8>>>(16);
        let telemetry = Arc::new(RwLock::new(DestinationTelemetry {
            destination_id: dest_id,
            name: dest.name.clone(),
            kind: dest.kind,
            state: OutputStateKind::Starting,
            elapsed_secs: 0.0,
            bitrate_kbps: 0.0,
            fps: 0.0,
            frames_encoded: 0,
            dropped_frames: 0,
            queue_depth: 0,
            output_target: output_target.clone(),
        }));

        let stop_t = stop.clone();
        let tel_t = telemetry.clone();
        let target_t = output_target.clone();

        let handle = thread::Builder::new()
            .name(format!("wc-out-{}", &dest_id.to_string()[..6]))
            .spawn(move || {
                run_ffmpeg_output_pipeline(
                    dest,
                    preset,
                    canvas_w,
                    canvas_h,
                    canvas_fps,
                    target_t,
                    video_rx,
                    audio_rx,
                    stop_t,
                    tel_t,
                );
            })
            .ok();

        self.pipelines.write().insert(
            dest_id,
            ActivePipeline {
                stop,
                video_tx,
                telemetry,
                _handle: handle,
            },
        );
        Ok(output_target)
    }
}

impl Drop for OutputEngine {
    fn drop(&mut self) {
        self.stop_all();
    }
}

#[allow(clippy::too_many_arguments)]
fn run_ffmpeg_output_pipeline(
    dest: OutputDestination,
    preset: EncoderPreset,
    canvas_w: u32,
    canvas_h: u32,
    canvas_fps: u32,
    target: String,
    video_rx: Receiver<Arc<Vec<u8>>>,
    audio_rx: Receiver<Vec<i16>>,
    stop: Arc<AtomicBool>,
    telemetry: Arc<RwLock<DestinationTelemetry>>,
) {
    let started = Instant::now();

    loop {
        // Cross-platform synchronized 48kHz stereo PCM audio bridge:
        // Unix named FIFO on Linux/macOS; zero-unsafe localhost TCP bridge on Windows!
        let audio_bridge = if dest.kind != DestinationKind::VirtualCamera && preset.audio_enabled {
            crate::distributor::AudioBridge::create("wc_audio")
        } else {
            None
        };
        let has_audio_fifo = audio_bridge.is_some();

        let is_vaapi = preset.video_codec.ends_with("_vaapi")
            && Path::new("/dev/dri/renderD128").exists();

        let mut cmd = Command::new("ffmpeg");
        cmd.args(["-y", "-hide_banner", "-loglevel", "info"]);
        if is_vaapi {
            cmd.args(["-vaapi_device", "/dev/dri/renderD128"]);
        }
        cmd.args(["-fflags", "+genpts"]);
        crate::distributor::push_input_thread_queue_size(&mut cmd);
        cmd.args([
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "-s",
            &format!("{canvas_w}x{canvas_h}"),
            "-r",
            &canvas_fps.to_string(),
            "-i",
            "pipe:0",
        ]);

        if let Some(ref bridge) = audio_bridge {
            crate::distributor::push_input_thread_queue_size(&mut cmd);
            cmd.args([
                "-f",
                "s16le",
                "-ar",
                "48000",
                "-ac",
                "2",
                "-i",
                &bridge.ffmpeg_input_arg(),
            ]);
        }

        // Video filter (scale / flip / VAAPI hardware upload)
        let mut vf_parts = Vec::new();
        if dest.vcam_flip_h && dest.kind == DestinationKind::VirtualCamera {
            vf_parts.push("hflip".to_string());
        }
        if preset.width != canvas_w || preset.height != canvas_h {
            vf_parts.push(format!("scale={}:{}", preset.width, preset.height));
        }
        if is_vaapi {
            vf_parts.push("format=nv12,hwupload".to_string());
        }
        if !vf_parts.is_empty() {
            cmd.args(["-vf", &vf_parts.join(",")]);
        }

        if dest.kind == DestinationKind::VirtualCamera {
            cmd.args(["-f", "v4l2", "-pix_fmt", "yuv420p", &target]);
        } else {
            let vcodec = if preset.video_codec.is_empty() {
                "libx264"
            } else {
                &preset.video_codec
            };

            if !preset.video_enabled {
                cmd.arg("-vn");
            } else {
                cmd.args(["-c:v", vcodec, "-r", &preset.fps.clamp(1, 60).to_string(), "-fps_mode", "cfr"]);
                if !is_vaapi {
                    cmd.args(["-pix_fmt", "yuv420p"]);
                }
                let bufsize = if preset.use_custom_buffer && preset.buffer_size_kbps >= 300 {
                    preset.buffer_size_kbps
                } else {
                    preset.video_bitrate_kbps * 2
                };
                if vcodec == "libx264" {
                    let qpreset = if preset.quality_preset.is_empty() {
                        "veryfast"
                    } else {
                        &preset.quality_preset
                    };
                    cmd.args(["-preset", qpreset]);
                    if !preset.profile.is_empty() {
                        cmd.args(["-profile:v", &preset.profile]);
                    }
                    if !preset.tune.is_empty() && preset.tune != "(None)" {
                        cmd.args(["-tune", &preset.tune]);
                    }
                    if preset.rate_control == "CRF" {
                        cmd.args(["-crf", &preset.crf.clamp(10, 51).to_string()]);
                    } else if preset.rate_control == "VBR" {
                        cmd.args([
                            "-b:v",
                            &format!("{}k", preset.video_bitrate_kbps),
                            "-maxrate",
                            &format!("{}k", (preset.video_bitrate_kbps * 3) / 2),
                            "-bufsize",
                            &format!("{}k", bufsize),
                        ]);
                    } else {
                        // CBR
                        cmd.args([
                            "-b:v",
                            &format!("{}k", preset.video_bitrate_kbps),
                            "-maxrate",
                            &format!("{}k", preset.video_bitrate_kbps),
                            "-bufsize",
                            &format!("{}k", bufsize),
                        ]);
                    }
                    cmd.args(["-g", &preset.keyframe_interval_frames.max(15).to_string()]);
                    let mut x264_params: Vec<String> = Vec::new();
                    if preset.strict_cbr {
                        x264_params.push("nal-hrd=cbr".into());
                    }
                    if preset.keyframe_aligned {
                        x264_params.push("scenecut=0".into());
                    }
                    let custom = preset.x264_options.trim();
                    if !custom.is_empty() {
                        x264_params.push(custom.replace(' ', ":"));
                    }
                    if !x264_params.is_empty() {
                        cmd.args(["-x264-params", &x264_params.join(":")]);
                    }
                } else {
                    cmd.args([
                        "-b:v",
                        &format!("{}k", preset.video_bitrate_kbps),
                        "-g",
                        &preset.keyframe_interval_frames.max(15).to_string(),
                    ]);
                }
            }

            if has_audio_fifo && preset.audio_enabled {
                let acodec = if preset.audio_codec.is_empty() {
                    "aac"
                } else {
                    &preset.audio_codec
                };
                cmd.args([
                    "-af",
                    "aresample=async=1000:first_pts=0",
                    "-c:a",
                    acodec,
                    "-b:a",
                    &format!("{}k", preset.audio_bitrate_kbps.max(64)),
                    "-ar",
                    &preset.audio_sample_rate.max(22050).to_string(),
                    "-ac",
                    &preset.audio_channels.clamp(1, 2).to_string(),
                ]);
            } else if !preset.audio_enabled {
                cmd.arg("-an");
            }

            match dest.kind {
                DestinationKind::RecordToDisk => {
                    if target.ends_with(".mp4") || target.ends_with(".mov") {
                        cmd.args(["-movflags", "+faststart"]);
                    }
                    cmd.arg(&target);
                }
                DestinationKind::Srt => {
                    cmd.args(["-f", "mpegts", &target]);
                }
                _ => {
                    cmd.args(["-f", "flv", &target]);
                }
            }
        }

        cmd.stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());

        let mut child: Child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                if let Some(bridge) = audio_bridge {
                    bridge.cleanup();
                }
                telemetry.write().state = OutputStateKind::Error(e.to_string());
                break;
            }
        };

        // Shared monotonic master clock (OBS-style) locked to both CFR video & audio bridge
        let master_clock = Instant::now();

        // Spawn clock-locked cross-platform audio feeder (Unix FIFO or Windows TCP loopback)
        let audio_stop = Arc::new(AtomicBool::new(false));
        let audio_thread = audio_bridge.and_then(|bridge| {
            bridge.spawn_feeder("wc-out-aud-feed", audio_rx.clone(), audio_stop.clone(), master_clock)
        });

        // Spawn stderr parser for live bitrate/fps telemetry AND capture real connection errors
        let tel_err = telemetry.clone();
        let last_err: Arc<RwLock<Option<String>>> = Arc::new(RwLock::new(None));
        let last_err_t = last_err.clone();
        let stderr_thread = child.stderr.take().map(|stderr| {
            thread::spawn(move || {
                let reader = BufReader::new(stderr);
                for line in reader.lines().map_while(Result::ok) {
                    if line.contains("frame=") && line.contains("fps=") {
                        let mut t = tel_err.write();
                        t.state = OutputStateKind::Live;
                        if let Some(fps) = parse_ffmpeg_metric(&line, "fps=") {
                            t.fps = fps;
                        }
                        if let Some(br) = parse_ffmpeg_metric(&line, "bitrate=") {
                            t.bitrate_kbps = br;
                        }
                    } else if !line.trim().is_empty()
                        && (line.contains("Error")
                            || line.contains("Failed")
                            || line.contains("refused")
                            || line.contains("reset")
                            || line.contains("Operation not permitted")
                            || line.contains("I/O error"))
                    {
                        *last_err_t.write() = Some(line.trim().to_string());
                    }
                }
            })
        });

        telemetry.write().state = OutputStateKind::Starting;

        // Feed live video frames to ffmpeg stdin with OBS-style CFR frame pacing
        let out_fps = canvas_fps.clamp(1, 60) as u64;
        let frame_interval = Duration::from_nanos(1_000_000_000 / out_fps);
        if let Some(mut stdin) = child.stdin.take() {
            let mut last_frame: Option<Arc<Vec<u8>>> = None;
            let mut sent_frames: u64 = 0;

            while !stop.load(Ordering::Relaxed) {
                while let Ok(f) = video_rx.try_recv() {
                    last_frame = Some(f);
                }

                if last_frame.is_some() {
                    let target_time =
                        master_clock + Duration::from_nanos((sent_frames * 1_000_000_000) / out_fps);
                    let now = Instant::now();
                    if target_time > now {
                        let wait = (target_time - now).min(frame_interval);
                        if let Ok(newer) = video_rx.recv_timeout(wait) {
                            last_frame = Some(newer);
                        }
                        if Instant::now() + Duration::from_millis(1) < target_time {
                            continue;
                        }
                    }
                    if stdin.write_all(last_frame.as_ref().unwrap()).is_err() {
                        break;
                    }
                    sent_frames += 1;
                    let mut t = telemetry.write();
                    t.frames_encoded += 1;
                    t.elapsed_secs = started.elapsed().as_secs_f64();
                } else {
                    match video_rx.recv_timeout(Duration::from_millis(20)) {
                        Ok(f) => last_frame = Some(f),
                        Err(crossbeam_channel::RecvTimeoutError::Timeout) => {
                            telemetry.write().elapsed_secs = started.elapsed().as_secs_f64();
                        }
                        Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
                    }
                }
            }
            drop(stdin); // Closes video pipe cleanly so MP4 moov atom is finalized!
        }

        audio_stop.store(true, Ordering::Relaxed);
        let _ = child.wait();
        if let Some(h) = audio_thread {
            let _ = h.join();
        }
        if let Some(h) = stderr_thread {
            let _ = h.join();
        }

        if stop.load(Ordering::Relaxed)
            || !dest.auto_reconnect
            || !dest.kind.is_network_stream()
        {
            if let Some(err) = last_err.read().clone() {
                if !stop.load(Ordering::Relaxed) {
                    telemetry.write().state = OutputStateKind::Error(err);
                } else {
                    telemetry.write().state = OutputStateKind::Stopped;
                }
            } else {
                telemetry.write().state = OutputStateKind::Stopped;
            }
            break;
        }

        telemetry.write().state = match last_err.read().clone() {
            Some(err) => OutputStateKind::Error(err),
            None => OutputStateKind::Reconnecting,
        };
        thread::sleep(Duration::from_secs(3));
    }
}

fn parse_ffmpeg_metric(line: &str, key: &str) -> Option<f32> {
    let idx = line.find(key)?;
    let rest = line[idx + key.len()..].trim_start();
    let token = rest.split_whitespace().next()?;
    let num = token
        .trim_end_matches("kbits/s")
        .trim_end_matches("Mbits/s");
    num.parse::<f32>().ok()
}

pub(crate) fn resolve_recording_path(
    file_path: &str,
    file_naming: FileNamingMode,
    container: &str,
) -> String {
    let base = PathBuf::from(file_path);
    let stem = base
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("broadcast");
    let default_ext = if container.is_empty() { "mp4" } else { container };
    let ext = base
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or(default_ext);
    let parent = base.parent().unwrap_or_else(|| Path::new("/tmp"));
    let resolved = match file_naming {
        FileNamingMode::FilenameOnly => base,
        FileNamingMode::Timestamp => {
            let ts = Local::now().format("%Y%m%d_%H%M%S");
            parent.join(format!("{stem}_{ts}.{ext}"))
        }
        FileNamingMode::AutoIncrement => {
            let mut n = 1u32;
            loop {
                let cand = parent.join(format!("{stem}_{n:03}.{ext}"));
                if !cand.exists() {
                    break cand;
                }
                n += 1;
            }
        }
    };
    resolved.to_string_lossy().to_string()
}

fn resolve_output_target(dest: &OutputDestination) -> Result<String> {
    match dest.kind {
        DestinationKind::RecordToDisk => Ok(resolve_recording_path(
            &dest.file_path,
            dest.file_naming,
            "mp4",
        )),
        DestinationKind::Srt => {
            let host = dest.address.trim();
            let port = dest.srt_port;
            let mode = if dest.srt_mode_listener {
                "listener"
            } else {
                "caller"
            };
            let mut url = format!("srt://{host}:{port}?mode={mode}");
            if !dest.srt_passphrase.is_empty() {
                url.push_str(&format!("&passphrase={}", dest.srt_passphrase));
            }
            if !dest.srt_stream_id.is_empty() {
                url.push_str(&format!("&streamid={}", dest.srt_stream_id));
            }
            Ok(url)
        }
        DestinationKind::VirtualCamera => Ok(dest.vcam_device.clone()),
        _ => {
            let addr = dest.address.trim().trim_end_matches('/');
            let key = dest.stream_key.trim().trim_start_matches('/');
            if key.is_empty() {
                Ok(addr.to_string())
            } else {
                Ok(format!("{addr}/{key}"))
            }
        }
    }
}

fn default_fallback_preset(w: u32, h: u32, fps: u32) -> EncoderPreset {
    EncoderPreset {
        id: "fallback".into(),
        name: "Default H.264".into(),
        group: "Default".into(),
        width: w,
        height: h,
        fps,
        video_codec: "libx264".into(),
        video_bitrate_kbps: 4000,
        keyframe_interval_frames: fps * 2,
        profile: "main".into(),
        audio_codec: "aac".into(),
        audio_bitrate_kbps: 192,
        audio_sample_rate: 48000,
        audio_channels: 2,
        container: "mp4".into(),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossbeam_channel::bounded;

    #[test]
    fn real_mp4_recording_produces_valid_playable_file() {
        let tmp_mp4 = std::env::temp_dir().join("wirecast_rs_real_record_test.mp4");
        let _ = std::fs::remove_file(&tmp_mp4);

        let engine = OutputEngine::new();
        let dest = OutputDestination {
            id: Uuid::new_v4(),
            name: "Test MP4".into(),
            enabled: true,
            kind: DestinationKind::RecordToDisk,
            encoder_preset_id: "test".into(),
            audio_track: 1,
            address: String::new(),
            stream_key: String::new(),
            user_agent: String::new(),
            username: String::new(),
            password: String::new(),
            srt_port: 9000,
            srt_passphrase: String::new(),
            srt_stream_id: String::new(),
            srt_mode_listener: false,
            file_path: tmp_mp4.to_string_lossy().to_string(),
            file_naming: FileNamingMode::FilenameOnly,
            vcam_device: String::new(),
            vcam_flip_h: false,
            stream_delay_secs: 0,
            live_captions: false,
            auto_reconnect: false,
        };
        let preset = default_fallback_preset(320, 180, 15);
        engine
            .start_recording(&[dest], &[preset], 320, 180, 15, || {
                let (_tx, rx) = bounded(8);
                rx
            })
            .unwrap();

        let frame = Arc::new(vec![128u8; 320 * 180 * 4]);
        for _ in 0..20 {
            engine.push_program_frame(frame.clone());
            thread::sleep(Duration::from_millis(35));
        }
        engine.stop_recording();

        assert!(tmp_mp4.exists(), "Recorded MP4 file must exist");
        let meta = std::fs::metadata(&tmp_mp4).unwrap();
        assert!(meta.len() > 1000, "MP4 file must contain real encoded video data (got {} bytes)", meta.len());

        // Verify with ffprobe
        let probe = Command::new("ffprobe")
            .args(["-v", "error", "-show_entries", "stream=codec_name,width,height", "-of", "csv=p=0"])
            .arg(&tmp_mp4)
            .output()
            .unwrap();
        assert!(probe.status.success());
        let out = String::from_utf8_lossy(&probe.stdout);
        assert!(out.contains("h264") && out.contains("320,180"), "ffprobe output: {out}");

        let _ = std::fs::remove_file(&tmp_mp4);
    }

    #[test]
    fn hw_encoder_detection_finds_h264() {
        let encs = detect_available_hw_encoders();
        assert!(!encs.is_empty());
        assert!(encs.iter().any(|e| e.contains("264") || e.contains("x264")));
    }
}

/// Detect active Linux `v4l2loopback` virtual camera device paths (`/dev/video*`)
pub fn detect_v4l2loopback_devices() -> Vec<String> {
    let mut devs = Vec::new();
    #[cfg(target_os = "linux")]
    {
        if let Ok(entries) = std::fs::read_dir("/sys/devices/virtual/video4linux") {
            for e in entries.flatten() {
                if let Some(name) = e.file_name().to_str() {
                    let dev = format!("/dev/{name}");
                    if Path::new(&dev).exists() {
                        devs.push(dev);
                    }
                }
            }
        }
    }
    devs.sort();
    devs
}

pub fn v4l2loopback_setup_command() -> &'static str {
    "sudo modprobe v4l2loopback devices=1 video_nr=10 card_label=\"Lelo Stream Virtual Camera\" exclusive_caps=1"
}
