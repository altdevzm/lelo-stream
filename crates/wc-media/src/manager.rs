use crate::devices::probe_media_duration;
use crate::frame::{SourceStatus, VideoFrame};
use parking_lot::RwLock;
use std::collections::HashMap;
use std::io::Read;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use uuid::Uuid;
use wc_core::{MediaKind, PlaybackEndAction, SourceSpec};

#[derive(Debug, Clone)]
pub enum PlaybackCommand {
    Play,
    Pause,
    Seek(f64),
    SetSpeed(f32),
    SetMarks { mark_in: f64, mark_out: f64 },
}

struct PlaybackShared {
    playing: AtomicBool,
    speed_x100: AtomicU64, // speed * 100
    position_ms: AtomicU64,
    duration_ms: AtomicU64,
    mark_in_ms: AtomicU64,
    mark_out_ms: AtomicU64,
    seek_request_ms: RwLock<Option<f64>>,
    end_action: RwLock<PlaybackEndAction>,
}

struct RunningSource {
    key: String,
    stop: Arc<AtomicBool>,
    latest_frame: Arc<RwLock<Option<VideoFrame>>>,
    status: Arc<RwLock<SourceStatus>>,
    playback: Arc<PlaybackShared>,
    _handle: Option<JoinHandle<()>>,
}

/// Manages real-time non-blocking video capture & media decoding workers
pub struct MediaEngine {
    sources: RwLock<HashMap<Uuid, RunningSource>>,
    image_cache: RwLock<HashMap<String, VideoFrame>>,
}

impl Default for MediaEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl MediaEngine {
    pub fn new() -> Self {
        Self {
            sources: RwLock::new(HashMap::new()),
            image_cache: RwLock::new(HashMap::new()),
        }
    }

    /// Ensure a worker is running for the given layer ID and source specification
    pub fn ensure_source(&self, layer_id: Uuid, spec: &SourceSpec) {
        let key = source_cache_key(spec);
        {
            let map = self.sources.read();
            if let Some(existing) = map.get(&layer_id) {
                if existing.key == key {
                    return;
                }
            }
        }
        self.stop_source(layer_id);

        match spec {
            SourceSpec::Camera {
                device_path,
                width,
                height,
                fps,
                ..
            } => {
                #[cfg(target_os = "linux")]
                let args = vec![
                    "-f".into(),
                    "v4l2".into(),
                    "-framerate".into(),
                    fps.to_string(),
                    "-video_size".into(),
                    format!("{width}x{height}"),
                    "-i".into(),
                    device_path.clone(),
                ];
                #[cfg(target_os = "macos")]
                let args = vec![
                    "-f".into(),
                    "avfoundation".into(),
                    "-framerate".into(),
                    fps.to_string(),
                    "-video_size".into(),
                    format!("{width}x{height}"),
                    "-i".into(),
                    format!("{device_path}:none"),
                ];
                #[cfg(target_os = "windows")]
                let args = vec![
                    "-f".into(),
                    "dshow".into(),
                    "-framerate".into(),
                    fps.to_string(),
                    "-video_size".into(),
                    format!("{width}x{height}"),
                    "-i".into(),
                    device_path.clone(),
                ];
                self.spawn_ffmpeg_video(layer_id, key, *width, *height, *fps, args, false, None);
            }
            SourceSpec::ScreenCapture {
                display,
                x,
                y,
                width,
                height,
                fps,
            } => {
                #[cfg(target_os = "linux")]
                if display.starts_with("pipewire://") {
                    self.spawn_wayland_pipewire_capture(layer_id, key, *width, *height, *fps);
                    return;
                }
                #[cfg(target_os = "linux")]
                let args = vec![
                    "-f".into(),
                    "x11grab".into(),
                    "-framerate".into(),
                    fps.to_string(),
                    "-video_size".into(),
                    format!("{width}x{height}"),
                    "-i".into(),
                    format!("{display}+{x},{y}"),
                ];
                #[cfg(target_os = "macos")]
                let args = {
                    let _ = (x, y);
                    vec![
                        "-f".into(),
                        "avfoundation".into(),
                        "-framerate".into(),
                        fps.to_string(),
                        "-i".into(),
                        format!("{display}:none"),
                    ]
                };
                #[cfg(target_os = "windows")]
                let args = vec![
                    "-f".into(),
                    "gdigrab".into(),
                    "-framerate".into(),
                    fps.to_string(),
                    "-offset_x".into(),
                    x.to_string(),
                    "-offset_y".into(),
                    y.to_string(),
                    "-video_size".into(),
                    format!("{width}x{height}"),
                    "-i".into(),
                    display.clone(),
                ];
                self.spawn_ffmpeg_video(layer_id, key, *width, *height, *fps, args, false, None);
            }
            SourceSpec::NetworkStream {
                url,
                latency_ms: _,
                ..
            } => {
                let mut args = vec!["-re".into()];
                if url.starts_with("rtsp://") {
                    args.push("-rtsp_transport".into());
                    args.push("tcp".into());
                }
                args.push("-i".into());
                args.push(url.clone());
                self.spawn_ffmpeg_video(layer_id, key, 1280, 720, 30, args, false, None);
            }
            SourceSpec::WebPage {
                url,
                width,
                height,
                refresh_secs,
                ..
            } => {
                self.spawn_webpage_capture(
                    layer_id,
                    key,
                    url.clone(),
                    (*width).clamp(320, 1920),
                    (*height).clamp(180, 1080),
                    (*refresh_secs).max(2),
                );
            }
            SourceSpec::MediaFile { path, kind } => match kind {
                MediaKind::Image => {
                    let frame = self.load_image_cached(path);
                    let latest = Arc::new(RwLock::new(frame.clone()));
                    let status = Arc::new(RwLock::new(if let Some(f) = &frame {
                        SourceStatus::Live {
                            fps: 0.0,
                            width: f.width,
                            height: f.height,
                        }
                    } else {
                        SourceStatus::Error(format!("Unable to load image: {path}"))
                    }));
                    let playback = new_playback_shared(0.0);
                    self.sources.write().insert(
                        layer_id,
                        RunningSource {
                            key,
                            stop: Arc::new(AtomicBool::new(false)),
                            latest_frame: latest,
                            status,
                            playback,
                            _handle: None,
                        },
                    );
                }
                MediaKind::Video => {
                    let duration = probe_media_duration(Path::new(path)).unwrap_or(0.0);
                    self.spawn_ffmpeg_video(
                        layer_id,
                        key,
                        1280,
                        720,
                        30,
                        vec!["-re".into(), "-i".into(), path.clone()],
                        true,
                        Some((path.clone(), duration)),
                    );
                }
                MediaKind::Audio => {
                    // Audio-only file has no video frame; handled by audio mixer / ffmpeg playback
                }
            },
            _ => {
                // Widgets (Text, Clock, SolidColor, Scoreboard, Carousel, TestSignal) are rendered directly in wc-render
            }
        }
    }

    pub fn load_image_cached(&self, path: &str) -> Option<VideoFrame> {
        if let Some(cached) = self.image_cache.read().get(path) {
            return Some(cached.clone());
        }
        let img = image::open(path).ok()?;
        // Downscale huge imported images (>1280x720) to keep RAM footprint small
        let img = if img.width() > 1280 || img.height() > 720 {
            img.resize(1280, 720, image::imageops::FilterType::Triangle)
        } else {
            img
        };
        let rgba = img.to_rgba8();
        let (w, h) = rgba.dimensions();
        let frame = VideoFrame {
            width: w,
            height: h,
            rgba: Arc::new(rgba.into_raw()),
            pts_secs: 0.0,
            captured_at: Instant::now(),
            sequence: 1,
        };
        let mut cache = self.image_cache.write();
        if cache.len() >= 24 {
            cache.clear();
        }
        cache.insert(path.to_string(), frame.clone());
        Some(frame)
    }

    #[allow(clippy::too_many_arguments)]
    fn spawn_ffmpeg_video(
        &self,
        layer_id: Uuid,
        key: String,
        target_w: u32,
        target_h: u32,
        target_fps: u32,
        input_args: Vec<String>,
        is_media_file: bool,
        file_meta: Option<(String, f64)>,
    ) {
        let stop = Arc::new(AtomicBool::new(false));
        let latest_frame = Arc::new(RwLock::new(None));
        let status = Arc::new(RwLock::new(SourceStatus::Connecting));
        let duration = file_meta.as_ref().map(|(_, d)| *d).unwrap_or(0.0);
        let playback = new_playback_shared(duration);

        let stop_t = stop.clone();
        let frame_t = latest_frame.clone();
        let status_t = status.clone();
        let pb_t = playback.clone();

        // Decode no larger than the internal compositor canvas (854x480): decoding 720p/1080p
        // and then downscaling every frame in the compositor wasted CPU in both ffmpeg and Rust.
        let tw = target_w.clamp(160, 1920) as f32;
        let th = target_h.clamp(90, 1080) as f32;
        let fit = (854.0 / tw).min(480.0 / th).min(1.0);
        let out_w = (((tw * fit) as u32) & !1).max(160);
        let out_h = (((th * fit) as u32) & !1).max(90);
        let frame_bytes = (out_w * out_h * 4) as usize;
        let fps = target_fps.clamp(1, 30);

        let handle = thread::Builder::new()
            .name(format!("wc-media-{}", &layer_id.to_string()[..8]))
            .spawn(move || {
                let mut attempt: u32 = 0;
                let mut seq: u64 = 0;

                while !stop_t.load(Ordering::Relaxed) {
                    if !pb_t.playing.load(Ordering::Relaxed) {
                        *status_t.write() = SourceStatus::Paused;
                        thread::sleep(Duration::from_millis(25));
                        continue;
                    }

                    let seek_pos = pb_t.seek_request_ms.write().take();
                    let mark_in = pb_t.mark_in_ms.load(Ordering::Relaxed) as f64 / 1000.0;
                    let start_at = seek_pos.unwrap_or(if is_media_file {
                        let cur = pb_t.position_ms.load(Ordering::Relaxed) as f64 / 1000.0;
                        if cur > 0.1 { cur } else { mark_in }
                    } else {
                        0.0
                    });

                    let mut cmd = Command::new("ffmpeg");
                    cmd.args(["-hide_banner", "-loglevel", "error"]);
                    if is_media_file {
                        // Use clean 2-thread decoding without slow `-hwaccel auto` CUDA probing on every open/seek
                        cmd.args(["-threads", "2"]);
                    }
                    if is_media_file && start_at > 0.05 {
                        cmd.args(["-ss", &format!("{start_at:.3}")]);
                    }
                    cmd.args(&input_args);
                    cmd.args([
                        "-an",
                        "-vf",
                        &format!("scale={out_w}:{out_h}:flags=fast_bilinear"),
                        "-r",
                        &fps.to_string(),
                        "-f",
                        "rawvideo",
                        "-pix_fmt",
                        "rgba",
                        "pipe:1",
                    ]);
                    cmd.stdin(Stdio::null())
                        .stdout(Stdio::piped())
                        .stderr(Stdio::piped());

                    let mut child: Child = match cmd.spawn() {
                        Ok(c) => c,
                        Err(e) => {
                            attempt += 1;
                            *status_t.write() = SourceStatus::Reconnecting {
                                attempt,
                                last_error: e.to_string(),
                            };
                            thread::sleep(Duration::from_secs(2));
                            continue;
                        }
                    };

                    let mut stdout = match child.stdout.take() {
                        Some(s) => s,
                        None => {
                            let _ = child.kill();
                            let _ = child.wait();
                            thread::sleep(Duration::from_secs(1));
                            continue;
                        }
                    };

                    // Double-buffer swap avoids allocating & copying ~1.6 MB per video frame
                    let mut buf = vec![0u8; frame_bytes];
                    let mut spare_buf = vec![0u8; frame_bytes];
                    let mut current_pts = start_at;
                    let mut fps_timer = Instant::now();
                    let mut fps_frames = 0u32;
                    let mut measured_fps = fps as f32;

                    while !stop_t.load(Ordering::Relaxed) {
                        if !pb_t.playing.load(Ordering::Relaxed) {
                            *status_t.write() = SourceStatus::Paused;
                            break;
                        }
                        if pb_t.seek_request_ms.read().is_some() {
                            break;
                        }
                        if read_exact_or_stop(&mut stdout, &mut buf, &stop_t).is_err() {
                            break;
                        }
                        seq += 1;
                        fps_frames += 1;
                        let elapsed = fps_timer.elapsed().as_secs_f32();
                        if elapsed >= 1.0 {
                            measured_fps = fps_frames as f32 / elapsed;
                            fps_frames = 0;
                            fps_timer = Instant::now();
                        }

                        let speed = (pb_t.speed_x100.load(Ordering::Relaxed) as f64 / 100.0)
                            .clamp(0.25, 4.0);
                        current_pts += (1.0 / fps as f64) * speed;
                        pb_t.position_ms
                            .store((current_pts * 1000.0) as u64, Ordering::Relaxed);

                        let ready_buf = std::mem::replace(&mut buf, spare_buf);
                        let prev_frame = frame_t.write().replace(VideoFrame {
                            width: out_w,
                            height: out_h,
                            rgba: Arc::new(ready_buf),
                            pts_secs: current_pts,
                            captured_at: Instant::now(),
                            sequence: seq,
                        });
                        // Recycle previous frame allocation when no reader holds a clone
                        spare_buf = prev_frame
                            .and_then(|f| Arc::try_unwrap(f.rgba).ok())
                            .filter(|v| v.len() == frame_bytes)
                            .unwrap_or_else(|| vec![0u8; frame_bytes]);
                        *status_t.write() = SourceStatus::Live {
                            fps: measured_fps,
                            width: out_w,
                            height: out_h,
                        };
                        attempt = 0;

                        // Respect slow-motion / fast-forward pacing for media files
                        if is_media_file && (speed - 1.0).abs() > 0.05 {
                            let base_frame_ms = 1000.0 / fps as f64;
                            if speed < 1.0 {
                                let extra_ms = base_frame_ms * (1.0 / speed - 1.0);
                                thread::sleep(Duration::from_millis(extra_ms as u64));
                            }
                        }

                        // Respect Mark-Out point on media files
                        if is_media_file {
                            let mark_out =
                                pb_t.mark_out_ms.load(Ordering::Relaxed) as f64 / 1000.0;
                            if mark_out > mark_in + 0.1 && current_pts >= mark_out {
                                pb_t.position_ms
                                    .store((mark_in * 1000.0) as u64, Ordering::Relaxed);
                                break;
                            }
                        }
                    }

                    let _ = child.kill();
                    let _ = child.wait();

                    if stop_t.load(Ordering::Relaxed) {
                        break;
                    }

                    if is_media_file {
                        let end_act = *pb_t.end_action.read();
                        if pb_t.seek_request_ms.read().is_none()
                            && pb_t.playing.load(Ordering::Relaxed)
                        {
                            match end_act {
                                PlaybackEndAction::Loop => {
                                    pb_t.position_ms
                                        .store((mark_in * 1000.0) as u64, Ordering::Relaxed);
                                }
                                PlaybackEndAction::Hold | PlaybackEndAction::Remove => {
                                    pb_t.playing.store(false, Ordering::Relaxed);
                                    *status_t.write() = SourceStatus::Paused;
                                }
                            }
                        }
                    } else {
                        attempt += 1;
                        *status_t.write() = SourceStatus::Reconnecting {
                            attempt,
                            last_error: "Stream/device disconnected, retrying...".into(),
                        };
                        thread::sleep(Duration::from_secs(2));
                    }
                }
            })
            .ok();

        self.sources.write().insert(
            layer_id,
            RunningSource {
                key,
                stop,
                latest_frame,
                status,
                playback,
                _handle: handle,
            },
        );
    }

    pub fn latest_frame(&self, layer_id: Uuid) -> Option<VideoFrame> {
        self.sources
            .read()
            .get(&layer_id)
            .and_then(|s| s.latest_frame.read().clone())
    }

    pub fn source_status(&self, layer_id: Uuid) -> SourceStatus {
        self.sources
            .read()
            .get(&layer_id)
            .map(|s| s.status.read().clone())
            .unwrap_or(SourceStatus::Idle)
    }

    pub fn playback_position_and_duration(&self, layer_id: Uuid) -> Option<(f64, f64, bool)> {
        let map = self.sources.read();
        let src = map.get(&layer_id)?;
        let pos = src.playback.position_ms.load(Ordering::Relaxed) as f64 / 1000.0;
        let dur = src.playback.duration_ms.load(Ordering::Relaxed) as f64 / 1000.0;
        let playing = src.playback.playing.load(Ordering::Relaxed);
        Some((pos, dur, playing))
    }

    pub fn send_playback(&self, layer_id: Uuid, cmd: PlaybackCommand) {
        let map = self.sources.read();
        let Some(src) = map.get(&layer_id) else {
            return;
        };
        match cmd {
            PlaybackCommand::Play => src.playback.playing.store(true, Ordering::Relaxed),
            PlaybackCommand::Pause => src.playback.playing.store(false, Ordering::Relaxed),
            PlaybackCommand::Seek(secs) => {
                let clamped = secs.max(0.0);
                src.playback
                    .position_ms
                    .store((clamped * 1000.0) as u64, Ordering::Relaxed);
                *src.playback.seek_request_ms.write() = Some(clamped);
            }
            PlaybackCommand::SetSpeed(spd) => {
                src.playback
                    .speed_x100
                    .store((spd.clamp(0.25, 4.0) * 100.0) as u64, Ordering::Relaxed);
            }
            PlaybackCommand::SetMarks { mark_in, mark_out } => {
                src.playback
                    .mark_in_ms
                    .store((mark_in.max(0.0) * 1000.0) as u64, Ordering::Relaxed);
                src.playback
                    .mark_out_ms
                    .store((mark_out.max(0.0) * 1000.0) as u64, Ordering::Relaxed);
            }
        }
    }

    pub fn set_all_media_playing(&self, play: bool) {
        for src in self.sources.read().values() {
            src.playback.playing.store(play, Ordering::Relaxed);
        }
    }

    pub fn stop_source(&self, layer_id: Uuid) {
        if let Some(src) = self.sources.write().remove(&layer_id) {
            src.stop.store(true, Ordering::Relaxed);
        }
    }

    pub fn stop_all(&self) {
        let mut map = self.sources.write();
        for (_, src) in map.drain() {
            src.stop.store(true, Ordering::Relaxed);
        }
    }
}

impl Drop for MediaEngine {
    fn drop(&mut self) {
        self.stop_all();
    }
}

fn new_playback_shared(duration_secs: f64) -> Arc<PlaybackShared> {
    Arc::new(PlaybackShared {
        playing: AtomicBool::new(true),
        speed_x100: AtomicU64::new(100),
        position_ms: AtomicU64::new(0),
        duration_ms: AtomicU64::new((duration_secs.max(0.0) * 1000.0) as u64),
        mark_in_ms: AtomicU64::new(0),
        mark_out_ms: AtomicU64::new((duration_secs.max(0.0) * 1000.0) as u64),
        seek_request_ms: RwLock::new(None),
        end_action: RwLock::new(PlaybackEndAction::Loop),
    })
}

fn read_exact_or_stop(
    reader: &mut impl Read,
    buf: &mut [u8],
    stop: &AtomicBool,
) -> std::io::Result<()> {
    let mut filled = 0;
    while filled < buf.len() {
        if stop.load(Ordering::Relaxed) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::Interrupted,
                "stopped",
            ));
        }
        let n = reader.read(&mut buf[filled..])?;
        if n == 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::UnexpectedEof,
                "eof",
            ));
        }
        filled += n;
    }
    Ok(())
}

fn source_cache_key(spec: &SourceSpec) -> String {
    match spec {
        SourceSpec::Camera {
            device_path,
            width,
            height,
            fps,
            ..
        } => format!("cam:{device_path}:{width}x{height}@{fps}"),
        SourceSpec::ScreenCapture {
            display,
            x,
            y,
            width,
            height,
            fps,
        } => format!("scr:{display}:{x},{y}:{width}x{height}@{fps}"),
        SourceSpec::NetworkStream { url, .. } => format!("net:{url}"),
        SourceSpec::WebPage { url, width, height, .. } => format!("web:{url}:{width}x{height}"),
        SourceSpec::MediaFile { path, kind } => format!("file:{kind:?}:{path}"),
        _ => "widget".into(),
    }
}

impl MediaEngine {
    /// Native Wayland screen capture using GStreamer `pipewiresrc` outputting live RGBA frames
    #[cfg(target_os = "linux")]
    fn spawn_wayland_pipewire_capture(
        &self,
        layer_id: Uuid,
        key: String,
        target_w: u32,
        target_h: u32,
        target_fps: u32,
    ) {
        let out_w = target_w.clamp(320, 1920);
        let out_h = target_h.clamp(180, 1080);
        let fps = target_fps.clamp(5, 60);
        let stop = Arc::new(AtomicBool::new(false));
        let latest_frame = Arc::new(RwLock::new(None));
        let status = Arc::new(RwLock::new(SourceStatus::Connecting));
        let playback = new_playback_shared(0.0);

        let stop_c = stop.clone();
        let frame_c = latest_frame.clone();
        let status_c = status.clone();

        let handle = thread::spawn(move || {
            let frame_bytes = (out_w * out_h * 4) as usize;
            let mut buf = vec![0u8; frame_bytes];
            while !stop_c.load(Ordering::Relaxed) {
                let caps = format!(
                    "video/x-raw,format=RGBA,width={out_w},height={out_h},framerate={fps}/1"
                );
                let mut child = match Command::new("gst-launch-1.0")
                    .args([
                        "-q",
                        "pipewiresrc",
                        "do-timestamp=true",
                        "!",
                        "videoconvert",
                        "!",
                        "videoscale",
                        "!",
                        &caps,
                        "!",
                        "fdsink",
                        "fd=1",
                    ])
                    .stdout(Stdio::piped())
                    .stderr(Stdio::null())
                    .spawn()
                {
                    Ok(c) => c,
                    Err(e) => {
                        *status_c.write() = SourceStatus::Error(format!("Wayland PipeWire unavailable: {e}"));
                        thread::sleep(Duration::from_secs(3));
                        continue;
                    }
                };
                if let Some(mut stdout) = child.stdout.take() {
                    let mut seq: u64 = 0;
                    while !stop_c.load(Ordering::Relaxed) {
                        if read_exact_or_stop(&mut stdout, &mut buf, &stop_c).is_err() {
                            break;
                        }
                        seq += 1;
                        *frame_c.write() = Some(VideoFrame {
                            width: out_w,
                            height: out_h,
                            rgba: Arc::new(buf.clone()),
                            pts_secs: seq as f64 / fps.max(1) as f64,
                            sequence: seq,
                            captured_at: Instant::now(),
                        });
                        *status_c.write() = SourceStatus::Live {
                            fps: fps as f32,
                            width: out_w,
                            height: out_h,
                        };
                    }
                }
                let _ = child.kill();
                let _ = child.wait();
                if !stop_c.load(Ordering::Relaxed) {
                    thread::sleep(Duration::from_secs(2));
                }
            }
        });

        self.sources.write().insert(
            layer_id,
            RunningSource {
                key,
                stop,
                latest_frame,
                status,
                playback,
                _handle: Some(handle),
            },
        );
    }

    /// Live Web Page capture worker using system headless Chromium / Chrome / Firefox screenshot loop
    fn spawn_webpage_capture(
        &self,
        layer_id: Uuid,
        key: String,
        url: String,
        width: u32,
        height: u32,
        refresh_secs: u32,
    ) {
        let stop = Arc::new(AtomicBool::new(false));
        let latest_frame = Arc::new(RwLock::new(None));
        let status = Arc::new(RwLock::new(SourceStatus::Connecting));
        let playback = new_playback_shared(0.0);

        let stop_c = stop.clone();
        let frame_c = latest_frame.clone();
        let status_c = status.clone();

        let handle = thread::spawn(move || {
            let tmp_png = std::env::temp_dir().join(format!("wc_web_{layer_id}.png"));
            let browser = ["chromium", "google-chrome", "firefox"]
                .into_iter()
                .find(|b| Command::new(b).arg("--version").output().is_ok());

            let mut seq: u64 = 0;
            while !stop_c.load(Ordering::Relaxed) {
                let ok = match browser {
                    Some("firefox") => Command::new("firefox")
                        .args([
                            "--headless",
                            "--window-size",
                            &format!("{width},{height}"),
                            "--screenshot",
                            &tmp_png.to_string_lossy(),
                            &url,
                        ])
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .status()
                        .map(|s| s.success())
                        .unwrap_or(false),
                    Some(chrome) => Command::new(chrome)
                        .args([
                            "--headless",
                            "--disable-gpu",
                            &format!("--window-size={width},{height}"),
                            &format!("--screenshot={}", tmp_png.to_string_lossy()),
                            &url,
                        ])
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .status()
                        .map(|s| s.success())
                        .unwrap_or(false),
                    None => false,
                };
                if ok {
                    if let Ok(img) = image::open(&tmp_png) {
                        let rgba = img.to_rgba8();
                        let (w, h) = rgba.dimensions();
                        seq += 1;
                        *frame_c.write() = Some(VideoFrame {
                            width: w,
                            height: h,
                            rgba: Arc::new(rgba.into_raw()),
                            pts_secs: seq as f64 * refresh_secs as f64,
                            sequence: seq,
                            captured_at: Instant::now(),
                        });
                        *status_c.write() = SourceStatus::Live {
                            fps: 1.0 / refresh_secs as f32,
                            width: w,
                            height: h,
                        };
                    }
                } else {
                    *status_c.write() = SourceStatus::Error(format!("Web render failed for {url}"));
                }
                for _ in 0..(refresh_secs * 10) {
                    if stop_c.load(Ordering::Relaxed) {
                        break;
                    }
                    thread::sleep(Duration::from_millis(100));
                }
            }
            let _ = std::fs::remove_file(&tmp_png);
        });

        self.sources.write().insert(
            layer_id,
            RunningSource {
                key,
                stop,
                latest_frame,
                status,
                playback,
                _handle: Some(handle),
            },
        );
    }
}
