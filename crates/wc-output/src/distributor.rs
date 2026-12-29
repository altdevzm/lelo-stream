use crate::manager::{DestinationTelemetry, OutputStateKind, resolve_recording_path};
use anyhow::{Context, Result};
use crossbeam_channel::{Receiver, Sender, TrySendError, bounded};
use parking_lot::RwLock;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use uuid::Uuid;
use wc_core::{DestinationKind, EncoderPreset, OutputDestination};

/// Bounded per-destination packet queue capacity (protects RAM & prevents backpressure across destinations)
pub const DIST_QUEUE_CAPACITY: usize = 128;

/// Unique key identifying a shared encoding profile.
/// All destinations matching this key share ONE video+audio encoder (zero redundant encoding!).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct EncoderProfileKey {
    pub video_codec: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub video_bitrate_kbps: u32,
    pub rate_control: String,
    pub crf: u32,
    pub keyframe_interval_frames: u32,
    pub quality_preset: String,
    pub profile: String,
    pub audio_enabled: bool,
    pub audio_bitrate_kbps: u32,
    pub audio_sample_rate: u32,
    pub audio_channels: u32,
}

impl EncoderProfileKey {
    pub fn from_preset(p: &EncoderPreset) -> Self {
        Self {
            video_codec: p.video_codec.clone(),
            width: p.width,
            height: p.height,
            fps: p.fps.clamp(1, 60),
            video_bitrate_kbps: p.video_bitrate_kbps,
            rate_control: p.rate_control.clone(),
            crf: p.crf,
            keyframe_interval_frames: p.keyframe_interval_frames.max(1),
            quality_preset: p.quality_preset.clone(),
            profile: p.profile.clone(),
            audio_enabled: p.audio_enabled,
            audio_bitrate_kbps: p.audio_bitrate_kbps,
            audio_sample_rate: p.audio_sample_rate,
            audio_channels: p.audio_channels.clamp(1, 2),
        }
    }
}

/// Reusable zero-copy encoded MPEG-TS packet chunk fanned out across all subscribed destinations
#[derive(Debug)]
pub struct EncodedChunk {
    pub bytes: Vec<u8>,
    pub seq: u64,
}

struct DistSubscriber {
    dest_id: Uuid,
    tx: Sender<Arc<EncodedChunk>>,
    dropped_packets: Arc<AtomicU64>,
}

struct SharedEncoderWorker {
    stop: Arc<AtomicBool>,
    video_tx: Sender<Arc<Vec<u8>>>,
    subscribers: Arc<RwLock<Vec<DistSubscriber>>>,
    bytes_encoded: Arc<AtomicU64>,
    frames_encoded: Arc<AtomicU64>,
    started_at: Instant,
    _handle: Option<JoinHandle<()>>,
}

struct DistributionWorker {
    profile_key: EncoderProfileKey,
    stop: Arc<AtomicBool>,
    telemetry: Arc<RwLock<DestinationTelemetry>>,
    dropped_packets: Arc<AtomicU64>,
    queue_tx: Sender<Arc<EncodedChunk>>,
    _handle: Option<JoinHandle<()>>,
}

#[derive(Debug, Clone, Default)]
pub struct SharedHubStats {
    pub active_encoders: usize,
    pub active_destinations: usize,
    pub total_frames_encoded: u64,
    pub total_encoded_mbps: f32,
    pub aggregate_upload_mbps: f32,
    pub max_queue_depth: usize,
    pub total_dropped_packets: u64,
}

/// Shared Encode-Once + Independent Bounded Multi-Destination Distribution Hub.
/// Encodes each unique EncoderProfileKey ONCE into reusable `Arc<EncodedChunk>` MPEG-TS packets
/// and fans them out zero-copy to independent RTMP, SRT, and Local Disk remuxer workers.
pub struct SharedEncoderHub {
    encoders: RwLock<HashMap<EncoderProfileKey, SharedEncoderWorker>>,
    distributors: RwLock<HashMap<Uuid, DistributionWorker>>,
}

impl Default for SharedEncoderHub {
    fn default() -> Self {
        Self::new()
    }
}

impl SharedEncoderHub {
    pub fn new() -> Self {
        Self {
            encoders: RwLock::new(HashMap::new()),
            distributors: RwLock::new(HashMap::new()),
        }
    }

    /// Attach a destination to a shared encoder (reusing an existing encoder if the profile matches!)
    pub fn add_destination(
        &self,
        dest: OutputDestination,
        preset: EncoderPreset,
        canvas_w: u32,
        canvas_h: u32,
        canvas_fps: u32,
        audio_rx_factory: impl FnOnce() -> Receiver<Vec<i16>>,
    ) -> Result<String> {
        let dest_id = dest.id;
        // Stop any existing worker for this destination first
        self.remove_destination(dest_id);

        let key = EncoderProfileKey::from_preset(&preset);
        let output_target = match dest.kind {
            DestinationKind::RecordToDisk => {
                resolve_recording_path(&dest.file_path, dest.file_naming, &preset.container)
            }
            DestinationKind::Srt => format!(
                "srt://{}:{}?mode={}{}",
                dest.address.trim(),
                dest.srt_port,
                if dest.srt_mode_listener { "listener" } else { "caller" },
                if dest.srt_stream_id.is_empty() {
                    String::new()
                } else {
                    format!("&streamid={}", dest.srt_stream_id)
                }
            ),
            _ => {
                let base = dest.address.trim().trim_end_matches('/');
                let key = dest.stream_key.trim().trim_start_matches('/');
                if key.is_empty() {
                    base.to_string()
                } else {
                    format!("{base}/{key}")
                }
            }
        };

        if dest.kind == DestinationKind::RecordToDisk {
            if let Some(parent) = Path::new(&output_target).parent() {
                std::fs::create_dir_all(parent)
                    .with_context(|| format!("Failed to create recording dir {}", parent.display()))?;
            }
        }

        // Ensure ONE SharedEncoderWorker exists for this EncoderProfileKey
        let subscribers_arc = {
            let mut enc_map = self.encoders.write();
            if let Some(existing) = enc_map.get(&key) {
                existing.subscribers.clone()
            } else {
                let worker = spawn_shared_encoder_worker(
                    preset.clone(),
                    canvas_w,
                    canvas_h,
                    canvas_fps,
                    audio_rx_factory(),
                );
                let subs = worker.subscribers.clone();
                enc_map.insert(key.clone(), worker);
                subs
            }
        };

        // Create independent bounded queue & worker for this destination
        let (q_tx, q_rx) = bounded::<Arc<EncodedChunk>>(DIST_QUEUE_CAPACITY);
        let dropped_packets = Arc::new(AtomicU64::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let telemetry = Arc::new(RwLock::new(DestinationTelemetry {
            destination_id: dest_id,
            name: dest.name.clone(),
            kind: dest.kind,
            state: OutputStateKind::Starting,
            elapsed_secs: 0.0,
            bitrate_kbps: 0.0,
            fps: preset.fps as f32,
            frames_encoded: 0,
            dropped_frames: 0,
            queue_depth: 0,
            output_target: output_target.clone(),
        }));

        subscribers_arc.write().push(DistSubscriber {
            dest_id,
            tx: q_tx.clone(),
            dropped_packets: dropped_packets.clone(),
        });

        let stop_t = stop.clone();
        let tel_t = telemetry.clone();
        let drop_t = dropped_packets.clone();
        let target_t = output_target.clone();
        let kind = dest.kind;
        let auto_reconnect = dest.auto_reconnect;
        let container = preset.container.clone();
        let audio_enabled = preset.audio_enabled;

        let handle = thread::Builder::new()
            .name(format!("wc-dist-{}", &dest_id.to_string()[..8]))
            .spawn(move || {
                distribution_worker_loop(
                    stop_t,
                    q_rx,
                    kind,
                    target_t,
                    container,
                    audio_enabled,
                    auto_reconnect,
                    tel_t,
                    drop_t,
                );
            })
            .ok();

        self.distributors.write().insert(
            dest_id,
            DistributionWorker {
                profile_key: key,
                stop,
                telemetry,
                dropped_packets,
                queue_tx: q_tx,
                _handle: handle,
            },
        );

        Ok(output_target)
    }

    /// Stop and cleanly finalize ONE destination without interrupting other destinations or shared encoders
    pub fn remove_destination(&self, dest_id: Uuid) {
        let removed = self.distributors.write().remove(&dest_id);
        let Some(dw) = removed else {
            return;
        };

        // Check if this destination is the LAST subscriber on its SharedEncoderWorker.
        // If it IS the last subscriber, shut down & flush the encoder FIRST while this subscriber
        // is still attached so the final GOP & MPEG-TS packets reach the remuxer before closing!
        let mut shutdown_enc: Option<SharedEncoderWorker> = None;
        {
            let mut enc_map = self.encoders.write();
            if let Some(enc) = enc_map.get(&dw.profile_key) {
                let is_last = {
                    let subs = enc.subscribers.read();
                    subs.len() <= 1 && subs.iter().all(|s| s.dest_id == dest_id)
                };
                if is_last {
                    shutdown_enc = enc_map.remove(&dw.profile_key);
                } else {
                    enc.subscribers.write().retain(|s| s.dest_id != dest_id);
                }
            }
        }

        if let Some(enc) = shutdown_enc {
            enc.stop.store(true, Ordering::Relaxed);
            drop(enc.video_tx);
            if let Some(h) = enc._handle {
                let _ = h.join();
            }
            enc.subscribers.write().retain(|s| s.dest_id != dest_id);
        }

        // Drop our copy of queue_tx + signal stop, then join worker so MP4 moov atom finalizes cleanly
        dw.stop.store(true, Ordering::Relaxed);
        drop(dw.queue_tx);
        if let Some(h) = dw._handle {
            let _ = h.join();
        }
    }

    pub fn remove_by_kind(&self, predicate: impl Fn(DestinationKind) -> bool) {
        let ids: Vec<Uuid> = self
            .distributors
            .read()
            .iter()
            .filter(|(_, d)| predicate(d.telemetry.read().kind))
            .map(|(id, _)| *id)
            .collect();
        for id in ids {
            self.remove_destination(id);
        }
    }

    pub fn stop_all(&self) {
        let ids: Vec<Uuid> = self.distributors.read().keys().copied().collect();
        for id in ids {
            self.remove_destination(id);
        }
        let leftover: Vec<SharedEncoderWorker> = self.encoders.write().drain().map(|(_, v)| v).collect();
        for enc in leftover {
            enc.stop.store(true, Ordering::Relaxed);
            drop(enc.video_tx);
            if let Some(h) = enc._handle {
                let _ = h.join();
            }
        }
    }

    /// Push one Program RGBA frame to each active SharedEncoderWorker (never blocks compositor/UI)
    pub fn push_program_frame(&self, frame: Arc<Vec<u8>>) {
        let map = self.encoders.read();
        for enc in map.values() {
            let _ = enc.video_tx.try_send(frame.clone());
        }
    }

    pub fn active_encoder_count(&self) -> usize {
        self.encoders.read().len()
    }

    pub fn active_destination_count(&self) -> usize {
        self.distributors.read().len()
    }

    pub fn has_streaming(&self) -> bool {
        self.distributors
            .read()
            .values()
            .any(|d| d.telemetry.read().kind.is_network_stream())
    }

    pub fn has_recording(&self) -> bool {
        self.distributors
            .read()
            .values()
            .any(|d| d.telemetry.read().kind == DestinationKind::RecordToDisk)
    }

    pub fn destination_telemetry(&self, dest_id: Uuid) -> Option<DestinationTelemetry> {
        self.distributors.read().get(&dest_id).map(|d| {
            let mut t = d.telemetry.read().clone();
            t.queue_depth = d.queue_tx.len();
            t.dropped_frames = d.dropped_packets.load(Ordering::Relaxed);
            t
        })
    }

    pub fn telemetry_list(&self) -> Vec<DestinationTelemetry> {
        self.distributors
            .read()
            .values()
            .map(|d| {
                let mut t = d.telemetry.read().clone();
                t.queue_depth = d.queue_tx.len();
                t.dropped_frames = d.dropped_packets.load(Ordering::Relaxed);
                t
            })
            .collect()
    }

    pub fn stats(&self) -> SharedHubStats {
        let enc_map = self.encoders.read();
        let dist_map = self.distributors.read();

        let mut total_encoded_mbps = 0.0_f32;
        let mut total_frames_encoded = 0u64;
        for enc in enc_map.values() {
            let secs = enc.started_at.elapsed().as_secs_f32().max(0.5);
            let bytes = enc.bytes_encoded.load(Ordering::Relaxed) as f32;
            total_encoded_mbps += (bytes * 8.0 / 1_000_000.0) / secs;
            total_frames_encoded += enc.frames_encoded.load(Ordering::Relaxed);
        }

        let mut aggregate_upload_mbps = 0.0_f32;
        let mut max_queue_depth = 0usize;
        let mut total_dropped_packets = 0u64;
        for d in dist_map.values() {
            let t = d.telemetry.read();
            if t.kind.is_network_stream() && t.state == OutputStateKind::Live {
                aggregate_upload_mbps += t.bitrate_kbps / 1000.0;
            }
            max_queue_depth = max_queue_depth.max(d.queue_tx.len());
            total_dropped_packets += d.dropped_packets.load(Ordering::Relaxed);
        }

        SharedHubStats {
            active_encoders: enc_map.len(),
            active_destinations: dist_map.len(),
            total_frames_encoded,
            total_encoded_mbps,
            aggregate_upload_mbps,
            max_queue_depth,
            total_dropped_packets,
        }
    }
}

impl Drop for SharedEncoderHub {
    fn drop(&mut self) {
        self.stop_all();
    }
}

fn spawn_shared_encoder_worker(
    preset: EncoderPreset,
    canvas_w: u32,
    canvas_h: u32,
    canvas_fps: u32,
    audio_rx: Receiver<Vec<i16>>,
) -> SharedEncoderWorker {
    let stop = Arc::new(AtomicBool::new(false));
    let (video_tx, video_rx) = bounded::<Arc<Vec<u8>>>(4);
    let subscribers = Arc::new(RwLock::new(Vec::<DistSubscriber>::new()));
    let bytes_encoded = Arc::new(AtomicU64::new(0));
    let frames_encoded = Arc::new(AtomicU64::new(0));
    let started_at = Instant::now();

    let stop_t = stop.clone();
    let subs_t = subscribers.clone();
    let bytes_t = bytes_encoded.clone();
    let frames_t = frames_encoded.clone();

    let handle = thread::Builder::new()
        .name("wc-shared-enc".into())
        .spawn(move || {
            shared_encoder_loop(
                stop_t,
                video_rx,
                audio_rx,
                preset,
                canvas_w,
                canvas_h,
                canvas_fps,
                subs_t,
                bytes_t,
                frames_t,
            );
        })
        .ok();

    SharedEncoderWorker {
        stop,
        video_tx,
        subscribers,
        bytes_encoded,
        frames_encoded,
        started_at,
        _handle: handle,
    }
}

#[allow(clippy::too_many_arguments, unused_variables)]
fn shared_encoder_loop(
    stop: Arc<AtomicBool>,
    video_rx: Receiver<Arc<Vec<u8>>>,
    audio_rx: Receiver<Vec<i16>>,
    preset: EncoderPreset,
    canvas_w: u32,
    canvas_h: u32,
    canvas_fps: u32,
    subscribers: Arc<RwLock<Vec<DistSubscriber>>>,
    bytes_encoded: Arc<AtomicU64>,
    frames_encoded: Arc<AtomicU64>,
) {
    let fps = preset.fps.clamp(1, 60);
    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-hide_banner", "-loglevel", "error"]);

    let use_vaapi =
        (preset.video_codec == "h264_vaapi" || preset.video_codec == "hevc_vaapi")
            && crate::manager::detect_available_hw_encoders()
                .iter()
                .any(|e| e == &preset.video_codec);
    if use_vaapi {
        cmd.args(["-vaapi_device", "/dev/dri/renderD128"]);
    }

    cmd.args(["-fflags", "+genpts"]);
    push_input_thread_queue_size(&mut cmd);
    cmd.args([
        "-f",
        "rawvideo",
        "-pix_fmt",
        "rgba",
        "-s",
        &format!("{canvas_w}x{canvas_h}"),
        "-r",
        &canvas_fps.clamp(1, 60).to_string(),
        "-i",
        "pipe:0",
    ]);

    // Cross-platform synchronized 48kHz stereo PCM audio bridge:
    // - Unix (Linux/macOS): named FIFO (with TCP loopback fallback)
    // - Windows: zero-unsafe localhost TCP loopback (`tcp://127.0.0.1:<port>`, TCP_NODELAY)
    let audio_bridge = if preset.audio_enabled {
        AudioBridge::create("wc_shared_aud")
    } else {
        None
    };
    let has_audio_fifo = audio_bridge.is_some();
    let mut audio_writer_handle: Option<JoinHandle<()>> = None;

    if let Some(ref bridge) = audio_bridge {
        push_input_thread_queue_size(&mut cmd);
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

    let vcodec = if use_vaapi {
        preset.video_codec.as_str()
    } else if preset.video_codec == "h264_vaapi" || preset.video_codec == "hevc_vaapi" {
        "libx264"
    } else {
        preset.video_codec.as_str()
    };

    if use_vaapi {
        cmd.args([
            "-vf",
            &format!("scale={}:{},format=nv12,hwupload", preset.width, preset.height),
        ]);
    } else {
        cmd.args([
            "-vf",
            &format!("scale={}:{}", preset.width, preset.height),
            "-pix_fmt",
            "yuv420p",
        ]);
    }

    cmd.args([
        "-c:v",
        vcodec,
        "-r",
        &fps.to_string(),
        "-fps_mode",
        "cfr",
        "-g",
        &preset.keyframe_interval_frames.max(1).to_string(),
        "-colorspace",
        "bt709",
        "-color_primaries",
        "bt709",
        "-color_trc",
        "bt709",
    ]);

    if vcodec == "libx264" || vcodec == "libx265" {
        cmd.args(["-preset", &preset.quality_preset]);
        if !preset.profile.is_empty() {
            cmd.args(["-profile:v", &preset.profile]);
        }
        if preset.tune != "(None)" && !preset.tune.is_empty() {
            cmd.args(["-tune", &preset.tune]);
        }
        if preset.rate_control == "CRF" {
            cmd.args(["-crf", &preset.crf.clamp(0, 51).to_string()]);
        } else {
            let br = format!("{}k", preset.video_bitrate_kbps);
            cmd.args(["-b:v", &br, "-maxrate", &br]);
            let buf_k = if preset.use_custom_buffer && preset.buffer_size_kbps > 0 {
                preset.buffer_size_kbps
            } else {
                preset.video_bitrate_kbps * 2
            };
            cmd.args(["-bufsize", &format!("{buf_k}k")]);
        }
        if vcodec == "libx264" {
            // Strict fixed GOP cadence required by Facebook Live & YouTube Live (2s keyframes)
            cmd.args(["-x264-params", "scenecut=0:repeat-headers=1"]);
        }
    } else {
        cmd.args(["-b:v", &format!("{}k", preset.video_bitrate_kbps)]);
    }

    if has_audio_fifo {
        cmd.args([
            "-af",
            "aresample=async=1000:first_pts=0",
            "-c:a",
            "aac",
            "-b:a",
            &format!("{}k", preset.audio_bitrate_kbps),
            "-ar",
            &preset.audio_sample_rate.to_string(),
            "-ac",
            &preset.audio_channels.clamp(1, 2).to_string(),
        ]);
    }

    // Output universal self-synchronizing MPEG-TS stream to pipe:1 for zero-copy remux fan-out!
    cmd.args(["-flush_packets", "1", "-f", "mpegts", "pipe:1"]);
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("[lelo-stream encoder] failed to spawn ffmpeg ({vcodec}): {e}");
            if let Some(bridge) = audio_bridge {
                bridge.cleanup();
            }
            subscribers.write().clear();
            return;
        }
    };

    let enc_stderr_handle = child.stderr.take().map(|stderr| {
        thread::Builder::new()
            .name("wc-enc-stderr".into())
            .spawn(move || {
                use std::io::{BufRead, BufReader};
                for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                    let t = line.trim();
                    if !t.is_empty() {
                        eprintln!("[lelo-stream encoder] {t}");
                    }
                }
            })
            .ok()
    });

    // Shared monotonic master clock (OBS-style) so Video CFR pacer and Audio pacer start at exact t=0
    let master_clock = Instant::now();

    if let Some(bridge) = audio_bridge {
        let stop_a = stop.clone();
        audio_writer_handle = bridge.spawn_feeder("wc-shared-aud-feed", audio_rx, stop_a, master_clock);
    }

    // Spawn stdout packet reader + zero-copy Arc fan-out thread
    let mut stdout = child.stdout.take();
    let stop_r = stop.clone();
    let subs_r = subscribers.clone();
    let bytes_r = bytes_encoded.clone();
    let reader_handle = thread::Builder::new()
        .name("wc-enc-fanout".into())
        .spawn(move || {
            let Some(mut out) = stdout.take() else {
                return;
            };
            // 188 * 64 = 12,032 bytes = 64 aligned MPEG-TS packets per chunk
            let mut buf = vec![0u8; 188 * 64];
            let mut seq = 0u64;
            loop {
                match out.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        seq += 1;
                        bytes_r.fetch_add(n as u64, Ordering::Relaxed);
                        let chunk = Arc::new(EncodedChunk {
                            bytes: buf[..n].to_vec(),
                            seq,
                        });
                        let mut subs = subs_r.write();
                        subs.retain(|s| match s.tx.try_send(chunk.clone()) {
                            Ok(()) => true,
                            Err(TrySendError::Full(_)) => {
                                // Fault isolation: drop packet ONLY for this slow/stalled destination!
                                s.dropped_packets.fetch_add(1, Ordering::Relaxed);
                                true
                            }
                            Err(TrySendError::Disconnected(_)) => false,
                        });
                    }
                    Err(_) => break,
                }
                if stop_r.load(Ordering::Relaxed) && subs_r.read().is_empty() {
                    break;
                }
            }
        })
        .ok();

    // OBS-style CFR Video Pacer: strictly emits 1 frame every (1/canvas_fps) locked to master_clock.
    // Repeats the last good frame whenever the UI renders slower than target FPS (prevents slow-mo & A/V drift!)
    // and drains stale queued frames (latest-frame-wins) so latency never builds up.
    let expected_bytes = (canvas_w * canvas_h * 4) as usize;
    let out_fps = canvas_fps.clamp(1, 60) as u64;
    let frame_interval = Duration::from_nanos(1_000_000_000 / out_fps);
    if let Some(mut stdin) = child.stdin.take() {
        let mut last_frame: Option<Arc<Vec<u8>>> = None;
        let mut sent_frames: u64 = 0;

        while !stop.load(Ordering::Relaxed) {
            // Drain channel so we always hold the freshest compositor frame
            while let Ok(f) = video_rx.try_recv() {
                if f.len() == expected_bytes {
                    last_frame = Some(f);
                }
            }

            if last_frame.is_some() {
                let target_time = master_clock + Duration::from_nanos((sent_frames * 1_000_000_000) / out_fps);
                let now = Instant::now();
                if target_time > now {
                    let wait = (target_time - now).min(frame_interval);
                    if let Ok(newer) = video_rx.recv_timeout(wait) {
                        if newer.len() == expected_bytes {
                            last_frame = Some(newer);
                        }
                    }
                    // Continue waiting until slot time if we still woke early
                    if Instant::now() + Duration::from_millis(1) < target_time {
                        continue;
                    }
                }
                let latest = last_frame.as_ref().unwrap();
                if stdin.write_all(latest).is_err() {
                    break;
                }
                sent_frames += 1;
                frames_encoded.fetch_add(1, Ordering::Relaxed);
            } else {
                // Waiting for first valid frame — avoid advancing CFR clock before stream starts
                match video_rx.recv_timeout(Duration::from_millis(20)) {
                    Ok(f) if f.len() == expected_bytes => {
                        last_frame = Some(f);
                    }
                    Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
                    _ => {}
                }
            }
        }
        // Close stdin cleanly so FFmpeg flushes final GOP & MPEG-TS packets!
        let _ = stdin.flush();
    }

    let _ = child.wait();
    if let Some(Some(h)) = enc_stderr_handle {
        let _ = h.join();
    }
    // Always disconnect subscribers when the encoder exits so remuxers never hang on a dead pipe
    subscribers.write().clear();
    if let Some(h) = reader_handle {
        let _ = h.join();
    }
    if let Some(h) = audio_writer_handle {
        let _ = h.join();
    }
}

/// Pass `-thread_queue_size 1024` only when the host FFmpeg build accepts it before `-i pipe:0`.
/// Certain Windows Chocolatey FFmpeg builds reject `-thread_queue_size` as an output-only option.
pub(crate) fn push_input_thread_queue_size(cmd: &mut Command) {
    static SUPPORTS_INPUT_TQS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let ok = *SUPPORTS_INPUT_TQS.get_or_init(|| {
        Command::new("ffmpeg")
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-thread_queue_size",
                "16",
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgba",
                "-s",
                "16x16",
                "-r",
                "15",
                "-i",
                "pipe:0",
                "-frames:v",
                "0",
                "-f",
                "null",
                "-",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .output()
            .map(|out| {
                let err = String::from_utf8_lossy(&out.stderr);
                out.status.success() && !err.contains("thread_queue_size")
            })
            .unwrap_or(false)
    });
    if ok {
        cmd.args(["-thread_queue_size", "1024"]);
    }
}

/// Cross-platform synchronized 48kHz stereo S16LE audio bridge to FFmpeg:
/// - **Linux / macOS**: Unix named FIFO (`mkfifo`), falling back to loopback TCP if needed.
/// - **Windows**: Pure-Rust zero-`unsafe` loopback TCP bridge (`tcp://127.0.0.1:<port>` with `TCP_NODELAY`).
pub(crate) enum AudioBridge {
    #[cfg(unix)]
    UnixFifo(std::path::PathBuf),
    TcpLoopback(std::net::TcpListener, std::net::SocketAddr),
}

impl AudioBridge {
    pub fn create(prefix: &str) -> Option<Self> {
        #[cfg(unix)]
        {
            let fifo_path = std::env::temp_dir().join(format!("{prefix}_{}.pcm", Uuid::new_v4()));
            if Command::new("mkfifo")
                .arg(&fifo_path)
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
            {
                return Some(Self::UnixFifo(fifo_path));
            }
        }
        let _ = prefix;
        let listener = std::net::TcpListener::bind("127.0.0.1:0").ok()?;
        let addr = listener.local_addr().ok()?;
        let _ = listener.set_nonblocking(true);
        Some(Self::TcpLoopback(listener, addr))
    }

    pub fn ffmpeg_input_arg(&self) -> String {
        match self {
            #[cfg(unix)]
            Self::UnixFifo(p) => p.to_string_lossy().to_string(),
            Self::TcpLoopback(_, addr) => format!("tcp://127.0.0.1:{}", addr.port()),
        }
    }

    pub fn spawn_feeder(
        self,
        thread_name: &str,
        audio_rx: Receiver<Vec<i16>>,
        stop: Arc<AtomicBool>,
        master_clock: Instant,
    ) -> Option<JoinHandle<()>> {
        thread::Builder::new()
            .name(thread_name.into())
            .spawn(move || match self {
                #[cfg(unix)]
                Self::UnixFifo(path) => {
                    if let Ok(mut f) = std::fs::OpenOptions::new().write(true).open(&path) {
                        write_clock_locked_audio_stream(&mut f, audio_rx, stop, master_clock);
                    }
                    let _ = std::fs::remove_file(&path);
                }
                Self::TcpLoopback(listener, _) => {
                    let deadline = Instant::now() + Duration::from_secs(5);
                    while !stop.load(Ordering::Relaxed) && Instant::now() < deadline {
                        match listener.accept() {
                            Ok((mut stream, _)) => {
                                let _ = stream.set_nodelay(true);
                                let _ = stream.set_nonblocking(false);
                                write_clock_locked_audio_stream(
                                    &mut stream,
                                    audio_rx,
                                    stop,
                                    master_clock,
                                );
                                break;
                            }
                            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                                thread::sleep(Duration::from_millis(5));
                            }
                            Err(_) => break,
                        }
                    }
                }
            })
            .ok()
    }

    pub fn cleanup(self) {
        #[cfg(unix)]
        if let Self::UnixFifo(path) = self {
            let _ = std::fs::remove_file(&path);
        }
    }
}

/// OBS-style clock-locked 48kHz stereo S16LE audio stream feeder (shared by Unix FIFO & Windows TCP bridge).
/// Guarantees zero cumulative A/V drift:
/// 1. Drains stale pre-start samples so audio t=0 matches video t=0.
/// 2. Tracks `frames_written` against `master_clock.elapsed() * 48000` (exact sample debt).
/// 3. Never injects extra silence on top of arriving audio — inserts silence ONLY when the
///    wall-clock truly outruns the buffer by >40ms, and trims excess buffered audio if >160ms
///    ahead (same drift-correction philosophy as OBS Studio `audio-io.c`).
pub(crate) fn write_clock_locked_audio_stream<W: Write>(
    writer: &mut W,
    audio_rx: Receiver<Vec<i16>>,
    stop: Arc<AtomicBool>,
    master_clock: Instant,
) {
    use std::collections::VecDeque;

    const SAMPLE_RATE: u64 = 48_000;
    const CHANNELS: usize = 2;
    const CHUNK_FRAMES: usize = 960; // 20 ms
    const MAX_QUEUE_FRAMES: usize = (SAMPLE_RATE as usize * 160) / 1000; // 160 ms cap
    const SILENCE_LEAD_FRAMES: u64 = (SAMPLE_RATE * 40) / 1000; // pad only if behind by >40 ms

    // Discard any stale PCM queued before FFmpeg connected so t=0 aligns with video
    while audio_rx.try_recv().is_ok() {}

    let mut queue: VecDeque<i16> = VecDeque::with_capacity(CHUNK_FRAMES * CHANNELS * 4);
    let mut frames_written: u64 = 0;
    let silence_bytes = vec![0u8; CHUNK_FRAMES * CHANNELS * 2];
    let mut out_bytes = Vec::with_capacity(CHUNK_FRAMES * CHANNELS * 2);

    while !stop.load(Ordering::Relaxed) {
        let mut disconnected = false;
        loop {
            match audio_rx.try_recv() {
                Ok(samples) => {
                    queue.extend(samples);
                }
                Err(crossbeam_channel::TryRecvError::Empty) => break,
                Err(crossbeam_channel::TryRecvError::Disconnected) => {
                    disconnected = true;
                    break;
                }
            }
        }
        if disconnected && queue.is_empty() {
            break;
        }

        let queued_frames = queue.len() / CHANNELS;
        if queued_frames > MAX_QUEUE_FRAMES {
            let drop_samples = (queued_frames - MAX_QUEUE_FRAMES) * CHANNELS;
            queue.drain(..drop_samples);
        }

        let elapsed_frames = (master_clock.elapsed().as_secs_f64() * SAMPLE_RATE as f64) as u64;

        if queue.len() >= CHUNK_FRAMES * CHANNELS {
            out_bytes.clear();
            for _ in 0..(CHUNK_FRAMES * CHANNELS) {
                if let Some(s) = queue.pop_front() {
                    out_bytes.extend_from_slice(&s.to_le_bytes());
                }
            }
            if writer.write_all(&out_bytes).is_err() {
                break;
            }
            frames_written += CHUNK_FRAMES as u64;
        } else if elapsed_frames > frames_written.saturating_add(SILENCE_LEAD_FRAMES) {
            if writer.write_all(&silence_bytes).is_err() {
                break;
            }
            frames_written += CHUNK_FRAMES as u64;
        } else {
            match audio_rx.recv_timeout(Duration::from_millis(5)) {
                Ok(samples) => queue.extend(samples),
                Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
                Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn distribution_worker_loop(
    stop: Arc<AtomicBool>,
    rx: Receiver<Arc<EncodedChunk>>,
    kind: DestinationKind,
    output_target: String,
    container: String,
    audio_enabled: bool,
    auto_reconnect: bool,
    telemetry: Arc<RwLock<DestinationTelemetry>>,
    dropped_packets: Arc<AtomicU64>,
) {
    let started_at = Instant::now();
    let mut backoff_secs = 1u64;
    let mut total_bytes_sent = 0u64;
    let mut total_chunks_sent = 0u64;

    loop {
        let mut child = match spawn_remuxer_process(kind, &output_target, &container, audio_enabled) {
            Ok(c) => c,
            Err(e) => {
                telemetry.write().state = OutputStateKind::Error(format!("Remux spawn failed: {e}"));
                if stop.load(Ordering::Relaxed) || !auto_reconnect || kind == DestinationKind::RecordToDisk {
                    break;
                }
                thread::sleep(Duration::from_secs(backoff_secs));
                backoff_secs = (backoff_secs * 2).min(8);
                continue;
            }
        };

        // Capture FFmpeg stderr so Facebook/YouTube rejection errors (bad key, TLS, reset, timeout)
        // are surfaced honestly instead of silently showing "Connected"!
        let last_err_line: Arc<RwLock<Option<String>>> = Arc::new(RwLock::new(None));
        let err_ref = last_err_line.clone();
        let stderr_handle = child.stderr.take().map(|stderr| {
            thread::Builder::new()
                .name("wc-dist-stderr".into())
                .spawn(move || {
                    use std::io::{BufRead, BufReader};
                    let reader = BufReader::new(stderr);
                    for line in reader.lines().map_while(Result::ok) {
                        let trimmed = line.trim();
                        if !trimmed.is_empty() {
                            eprintln!("[lelo-stream output] {trimmed}");
                            *err_ref.write() = Some(trimmed.to_string());
                        }
                    }
                })
                .ok()
        });

        // Stay in Starting ("Connecting") until packets are actively accepted with no immediate error!
        let attempt_started = Instant::now();
        telemetry.write().state = OutputStateKind::Starting;
        let mut pipe_err = false;
        let mut disconnected_cleanly = false;
        let mut attempt_chunks = 0u64;

        if let Some(mut stdin) = child.stdin.take() {
            loop {
                match rx.recv_timeout(Duration::from_millis(60)) {
                    Ok(chunk) => {
                        if stdin.write_all(&chunk.bytes).is_err() {
                            pipe_err = true;
                            break;
                        }
                        total_bytes_sent += chunk.bytes.len() as u64;
                        total_chunks_sent += 1;
                        attempt_chunks += 1;
                        let secs = started_at.elapsed().as_secs_f64().max(0.1);
                        let mut t = telemetry.write();
                        t.elapsed_secs = secs;
                        t.frames_encoded = total_chunks_sent;
                        t.bitrate_kbps = ((total_bytes_sent as f64 * 8.0 / 1000.0) / secs) as f32;
                        t.dropped_frames = dropped_packets.load(Ordering::Relaxed);
                        // Confirm Live ONLY after sustained handshake + real data flow (or immediately for local disk)
                        if (kind == DestinationKind::RecordToDisk
                            || (attempt_chunks >= 4 && attempt_started.elapsed() >= Duration::from_millis(1200)))
                            && last_err_line.read().is_none()
                        {
                            t.state = OutputStateKind::Live;
                        }
                    }
                    Err(crossbeam_channel::RecvTimeoutError::Timeout) => {
                        if stop.load(Ordering::Relaxed) && rx.is_empty() {
                            disconnected_cleanly = true;
                            break;
                        }
                    }
                    Err(crossbeam_channel::RecvTimeoutError::Disconnected) => {
                        disconnected_cleanly = true;
                        break;
                    }
                }
            }
            let _ = stdin.flush();
        }

        let status = child.wait();
        if let Some(Some(h)) = stderr_handle {
            let _ = h.join();
        }
        let err_detail = last_err_line.read().clone();
        let failed = pipe_err || !status.map(|s| s.success()).unwrap_or(false);

        if disconnected_cleanly || stop.load(Ordering::Relaxed) || kind == DestinationKind::RecordToDisk {
            if failed && kind != DestinationKind::RecordToDisk {
                telemetry.write().state = OutputStateKind::Error(
                    err_detail.unwrap_or_else(|| "Destination disconnected".into()),
                );
            } else {
                telemetry.write().state = OutputStateKind::Stopped;
            }
            break;
        }

        if failed {
            let reason = err_detail.unwrap_or_else(|| "Server closed connection (check stream key)".into());
            if auto_reconnect {
                telemetry.write().state = OutputStateKind::Error(reason);
                // Drain stale buffered packets while waiting so reconnect resumes fresh
                while rx.try_recv().is_ok() {
                    dropped_packets.fetch_add(1, Ordering::Relaxed);
                }
                for _ in 0..(backoff_secs * 10) {
                    if stop.load(Ordering::Relaxed) {
                        break;
                    }
                    thread::sleep(Duration::from_millis(100));
                }
                if !stop.load(Ordering::Relaxed) {
                    telemetry.write().state = OutputStateKind::Reconnecting;
                }
                backoff_secs = (backoff_secs * 2).min(8);
            } else {
                telemetry.write().state = OutputStateKind::Error(reason);
                break;
            }
        }
    }
}

fn spawn_remuxer_process(
    kind: DestinationKind,
    output_target: &str,
    container: &str,
    audio_enabled: bool,
) -> std::io::Result<Child> {
    let mut cmd = Command::new("ffmpeg");
    cmd.args([
        "-hide_banner",
        "-loglevel",
        "error",
        "-f",
        "mpegts",
        "-i",
        "pipe:0",
        "-c",
        "copy",
    ]);

    match kind {
        DestinationKind::RecordToDisk => {
            if container != "mkv" {
                if audio_enabled {
                    cmd.args(["-bsf:a", "aac_adtstoasc"]);
                }
                cmd.args(["-movflags", "+faststart"]);
            }
            cmd.args(["-y", output_target]);
        }
        DestinationKind::Srt => {
            cmd.args(["-f", "mpegts", output_target]);
        }
        _ => {
            // RTMP / RTMPS (YouTube, Facebook Live, Twitch, Custom RTMP)
            if audio_enabled {
                cmd.args(["-bsf:a", "aac_adtstoasc"]);
            }
            cmd.args([
                "-flvflags",
                "no_duration_filesize",
                "-rw_timeout",
                "10000000",
                "-f",
                "flv",
                output_target,
            ]);
        }
    }

    cmd.stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    cmd.spawn()
}

#[cfg(test)]
mod tests {
    use super::*;
    use wc_core::{FileNamingMode, default_encoder_presets};

    #[test]
    fn shared_encoder_encodes_once_and_fans_out_to_multiple_outputs_with_fault_isolation() {
        let hub = SharedEncoderHub::new();
        let mut preset = default_encoder_presets()[0].clone();
        preset.width = 320;
        preset.height = 180;
        preset.fps = 15;
        preset.video_bitrate_kbps = 500;
        preset.video_codec = "libx264".into();
        preset.quality_preset = "ultrafast".into();
        preset.keyframe_interval_frames = 15;
        preset.audio_enabled = false; // clean video-only shared-encode test
        preset.container = "mp4".into();

        let tmp_a = std::env::temp_dir().join(format!("wc_shared_a_{}.mp4", Uuid::new_v4()));
        let tmp_b = std::env::temp_dir().join(format!("wc_shared_b_{}.mp4", Uuid::new_v4()));

        let make_rec = |name: &str, path: &Path| OutputDestination {
            id: Uuid::new_v4(),
            name: name.into(),
            enabled: true,
            kind: DestinationKind::RecordToDisk,
            encoder_preset_id: preset.id.clone(),
            audio_track: 1,
            address: String::new(),
            stream_key: String::new(),
            user_agent: "Wirecast/FM 1.0".into(),
            username: String::new(),
            password: String::new(),
            srt_port: 9000,
            srt_passphrase: String::new(),
            srt_stream_id: String::new(),
            srt_mode_listener: false,
            file_path: path.to_string_lossy().to_string(),
            file_naming: FileNamingMode::FilenameOnly,
            vcam_device: "/dev/video10".into(),
            vcam_flip_h: false,
            stream_delay_secs: 0,
            live_captions: false,
            auto_reconnect: false,
        };

        let dest_a = make_rec("Healthy Output A", &tmp_a);
        let dest_b = make_rec("Healthy Output B", &tmp_b);
        let dest_dead = OutputDestination {
            id: Uuid::new_v4(),
            name: "Failing RTMP Dest".into(),
            enabled: true,
            kind: DestinationKind::RtmpServer,
            encoder_preset_id: preset.id.clone(),
            audio_track: 1,
            address: "rtmp://127.0.0.1:1/dead".into(),
            stream_key: "fail".into(),
            user_agent: "Wirecast/FM 1.0".into(),
            username: String::new(),
            password: String::new(),
            srt_port: 9000,
            srt_passphrase: String::new(),
            srt_stream_id: String::new(),
            srt_mode_listener: false,
            file_path: String::new(),
            file_naming: FileNamingMode::FilenameOnly,
            vcam_device: "/dev/video10".into(),
            vcam_flip_h: false,
            stream_delay_secs: 0,
            live_captions: false,
            auto_reconnect: false,
        };

        let (_, dummy_aud_rx) = bounded::<Vec<i16>>(8);
        hub.add_destination(dest_a.clone(), preset.clone(), 320, 180, 15, || dummy_aud_rx.clone())
            .unwrap();
        hub.add_destination(dest_b.clone(), preset.clone(), 320, 180, 15, || dummy_aud_rx.clone())
            .unwrap();
        hub.add_destination(dest_dead.clone(), preset.clone(), 320, 180, 15, || dummy_aud_rx.clone())
            .unwrap();

        // PROOF OF SHARED ENCODE-ONCE: 3 active destinations served by EXACTLY 1 shared encoder!
        assert_eq!(hub.active_encoder_count(), 1, "expected exactly ONE shared encoder for 3 matching destinations");
        assert_eq!(hub.active_destination_count(), 3);

        // Push 25 frames (~1.6s at 15fps)
        for f in 0..25u8 {
            let mut rgba = vec![0u8; 320 * 180 * 4];
            for px in rgba.chunks_exact_mut(4) {
                px[0] = f.wrapping_mul(10);
                px[1] = 80;
                px[2] = 190;
                px[3] = 255;
            }
            hub.push_program_frame(Arc::new(rgba));
            thread::sleep(Duration::from_millis(35));
        }

        // Stop all destinations cleanly so MP4 files finalize moov atoms
        hub.stop_all();
        assert_eq!(hub.active_encoder_count(), 0);

        // Verify BOTH healthy outputs produced real playable H.264 MP4 files despite the dead RTMP destination!
        for path in [&tmp_a, &tmp_b] {
            let meta = std::fs::metadata(path).expect("output mp4 must exist");
            assert!(meta.len() > 2000, "output mp4 too small: {} bytes", meta.len());
            let probe = Command::new("ffprobe")
                .args([
                    "-v",
                    "error",
                    "-select_streams",
                    "v:0",
                    "-show_entries",
                    "stream=codec_name,width,height",
                    "-of",
                    "csv=p=0",
                    &path.to_string_lossy(),
                ])
                .output()
                .expect("ffprobe available");
            let out = String::from_utf8_lossy(&probe.stdout);
            assert!(out.contains("h264") && out.contains("320,180"), "invalid mp4 probe: {out}");
            let _ = std::fs::remove_file(path);
        }
    }

    #[test]
    fn tcp_loopback_audio_bridge_streams_clock_locked_pcm() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let _ = listener.set_nonblocking(true);
        let bridge = AudioBridge::TcpLoopback(listener, addr);
        assert!(bridge.ffmpeg_input_arg().starts_with("tcp://127.0.0.1:"));

        let (tx, rx) = bounded::<Vec<i16>>(8);
        let stop = Arc::new(AtomicBool::new(false));
        let handle = bridge
            .spawn_feeder("test-tcp-aud", rx, stop.clone(), Instant::now())
            .expect("spawn tcp audio feeder");

        let mut client = std::net::TcpStream::connect(addr).expect("connect loopback");
        client
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();

        // Feed 1 real 20ms stereo block (960 frames * 2 channels = 1920 samples) after feeder starts
        thread::sleep(Duration::from_millis(15));
        let test_block: Vec<i16> = (0..1920).map(|i| ((i % 200) * 100) as i16).collect();
        tx.send(test_block.clone()).unwrap();

        let mut recv_buf = vec![0u8; 1920 * 2];
        std::io::Read::read_exact(&mut client, &mut recv_buf).expect("receive 20ms PCM block");
        let got_samples: Vec<i16> = recv_buf
            .chunks_exact(2)
            .map(|c| i16::from_le_bytes([c[0], c[1]]))
            .collect();
        assert_eq!(got_samples, test_block);

        stop.store(true, Ordering::Relaxed);
        let _ = handle.join();
    }
}
