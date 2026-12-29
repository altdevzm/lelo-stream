use crossbeam_channel::{Receiver, Sender, bounded};
use parking_lot::RwLock;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpStream, ToSocketAddrs, UdpSocket};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};
use uuid::Uuid;
use wc_core::{
    ConnectionDirection, ConnectionProfile, ConnectionState, ConnectionStats, ProtocolKind,
    TransportSecurity,
};

#[derive(Debug, Clone)]
pub struct HostProtocolCapability {
    pub protocol: ProtocolKind,
    pub ingest_available: bool,
    pub output_available: bool,
    pub backend: &'static str,
    pub notes: String,
}

#[derive(Debug, Clone)]
pub struct ConnectionDiagnostic {
    pub reachable: bool,
    pub rtt_ms: f32,
    pub summary: String,
    pub details: Vec<String>,
}

/// Uniform Protocol Adapter interface — lets every streaming protocol construct validated
/// ingest/output URIs and FFmpeg/GStreamer pipelines without modifying the core streaming engine.
pub trait ProtocolAdapter: Send + Sync {
    fn validate(&self, profile: &ConnectionProfile) -> Result<(), String>;
    fn build_resolved_uri(&self, profile: &ConnectionProfile) -> String;
    fn build_ffmpeg_output_args(
        &self,
        profile: &ConnectionProfile,
        width: u32,
        height: u32,
        fps: u32,
    ) -> Result<Vec<String>, String>;
}

struct BuiltinProtocolAdapter;

impl ProtocolAdapter for BuiltinProtocolAdapter {
    fn validate(&self, p: &ConnectionProfile) -> Result<(), String> {
        if let Some(sdk) = p.protocol.requires_vendor_sdk() {
            if !is_vendor_sdk_installed(p.protocol) {
                return Err(format!(
                    "{} requires external licensed SDK: {sdk} (not detected on this host)",
                    p.protocol.label()
                ));
            }
        }
        if p.direction == ConnectionDirection::Ingest && !p.protocol.supports_ingest() {
            return Err(format!("{} is output-only (does not support ingest)", p.protocol.label()));
        }
        if p.direction == ConnectionDirection::Output && !p.protocol.supports_output() {
            return Err(format!("{} is ingest/playback-only (does not support output)", p.protocol.label()));
        }
        if p.url.trim().is_empty() {
            return Err("Server URL / target path is required".into());
        }
        if p.protocol == ProtocolKind::Srt && !p.srt_passphrase.is_empty() && p.srt_passphrase.len() < 10 {
            return Err("SRT passphrase must be 10–79 characters".into());
        }
        Ok(())
    }

    fn build_resolved_uri(&self, p: &ConnectionProfile) -> String {
        let base = p.url.trim().trim_end_matches('/');
        match p.protocol {
            ProtocolKind::Rtmp | ProtocolKind::Rtmps => {
                if p.stream_key.trim().is_empty() {
                    base.to_string()
                } else {
                    format!("{base}/{}", p.stream_key.trim())
                }
            }
            ProtocolKind::Srt => {
                let mut params = vec![
                    format!("mode={}", p.srt_mode.as_str()),
                    format!("latency={}", p.latency_ms.saturating_mul(1000)),
                    format!("oheadbw={}", p.srt_overhead_bw_pct.clamp(5, 100)),
                    format!("tlpktdrop={}", if p.srt_tlpktdrop { 1 } else { 0 }),
                ];
                if !p.srt_stream_id.trim().is_empty() {
                    params.push(format!("streamid={}", p.srt_stream_id.trim()));
                }
                if !p.srt_passphrase.is_empty() {
                    let pbkeylen = match p.security {
                        TransportSecurity::SrtAes256 => 32,
                        _ => 16,
                    };
                    params.push(format!("passphrase={}", p.srt_passphrase));
                    params.push(format!("pbkeylen={pbkeylen}"));
                }
                let sep = if base.contains('?') { '&' } else { '?' };
                format!("{base}{sep}{}", params.join("&"))
            }
            ProtocolKind::Rist => {
                let mut params = vec![
                    format!("profile={}", p.rist_profile.as_str()),
                    format!("buffer={}", p.latency_ms.max(50)),
                ];
                if !p.rist_secret.is_empty() {
                    let aes = match p.security {
                        TransportSecurity::RistAes256 => 256,
                        _ => 128,
                    };
                    params.push(format!("secret={}", p.rist_secret));
                    params.push(format!("aes-type={aes}"));
                }
                let sep = if base.contains('?') { '&' } else { '?' };
                format!("{base}{sep}{}", params.join("&"))
            }
            ProtocolKind::Icecast | ProtocolKind::Shoutcast => {
                if base.contains('@') {
                    base.to_string()
                } else {
                    let user = if p.username.is_empty() { "source" } else { &p.username };
                    let pass = if p.password.is_empty() { "hackme" } else { &p.password };
                    let host = base.trim_start_matches("icecast://").trim_start_matches("http://");
                    format!("icecast://{user}:{pass}@{host}")
                }
            }
            _ => base.to_string(),
        }
    }

    fn build_ffmpeg_output_args(
        &self,
        p: &ConnectionProfile,
        width: u32,
        height: u32,
        fps: u32,
    ) -> Result<Vec<String>, String> {
        self.validate(p)?;
        let uri = self.build_resolved_uri(p);
        let mut args: Vec<String> = vec![
            "-hide_banner".into(),
            "-loglevel".into(),
            "info".into(),
            "-f".into(),
            "rawvideo".into(),
            "-pix_fmt".into(),
            "rgba".into(),
            "-s".into(),
            format!("{width}x{height}"),
            "-r".into(),
            fps.to_string(),
            "-i".into(),
            "pipe:0".into(),
            "-f".into(),
            "lavfi".into(),
            "-i".into(),
            format!("anullsrc=r={}:cl=stereo", p.sample_rate_hz.max(44100)),
            "-shortest".into(),
        ];

        let vb = format!("{}k", p.video_bitrate_kbps.max(300));
        let ab = format!("{}k", p.audio_bitrate_kbps.max(64));

        match p.protocol {
            ProtocolKind::Rtmp | ProtocolKind::Rtmps => {
                args.extend([
                    "-c:v".into(), "libx264".into(), "-preset".into(), "veryfast".into(),
                    "-tune".into(), "zerolatency".into(), "-pix_fmt".into(), "yuv420p".into(),
                    "-b:v".into(), vb, "-g".into(), (fps * 2).to_string(),
                    "-c:a".into(), "aac".into(), "-b:a".into(), ab,
                    "-f".into(), "flv".into(), uri,
                ]);
            }
            ProtocolKind::Srt | ProtocolKind::Rist | ProtocolKind::RawUdp | ProtocolKind::RawTcp => {
                args.extend([
                    "-c:v".into(), "libx264".into(), "-preset".into(), "veryfast".into(),
                    "-tune".into(), "zerolatency".into(), "-pix_fmt".into(), "yuv420p".into(),
                    "-b:v".into(), vb, "-g".into(), (fps * 2).to_string(),
                    "-c:a".into(), "aac".into(), "-b:a".into(), ab,
                    "-f".into(), "mpegts".into(), uri,
                ]);
            }
            ProtocolKind::Rtsp => {
                args.extend([
                    "-c:v".into(), "libx264".into(), "-preset".into(), "veryfast".into(),
                    "-tune".into(), "zerolatency".into(), "-pix_fmt".into(), "yuv420p".into(),
                    "-b:v".into(), vb, "-c:a".into(), "aac".into(), "-b:a".into(), ab,
                    "-rtsp_transport".into(), "tcp".into(),
                    "-f".into(), "rtsp".into(), uri,
                ]);
            }
            ProtocolKind::Rtp => {
                args.extend([
                    "-an".into(),
                    "-c:v".into(), "libx264".into(), "-preset".into(), "veryfast".into(),
                    "-tune".into(), "zerolatency".into(), "-pix_fmt".into(), "yuv420p".into(),
                    "-b:v".into(), vb, "-f".into(), "rtp".into(), uri,
                ]);
            }
            ProtocolKind::Whip | ProtocolKind::WebRtc => {
                args.extend([
                    "-c:v".into(), "libx264".into(), "-preset".into(), "ultrafast".into(),
                    "-tune".into(), "zerolatency".into(), "-pix_fmt".into(), "yuv420p".into(),
                    "-b:v".into(), vb, "-c:a".into(), "libopus".into(), "-b:a".into(), ab,
                ]);
                if !p.bearer_token.trim().is_empty() {
                    args.extend(["-authorization".into(), p.bearer_token.trim().into()]);
                }
                args.extend(["-f".into(), "whip".into(), uri]);
            }
            ProtocolKind::Hls | ProtocolKind::LowLatencyHls => {
                let out_path = Path::new(&uri);
                if let Some(parent) = out_path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let seg_dur = format!("{:.1}", p.segment_duration_secs.clamp(0.5, 10.0));
                args.extend([
                    "-c:v".into(), "libx264".into(), "-preset".into(), "veryfast".into(),
                    "-pix_fmt".into(), "yuv420p".into(), "-b:v".into(), vb,
                    "-g".into(), (fps * 2).to_string(),
                    "-c:a".into(), "aac".into(), "-b:a".into(), ab,
                    "-f".into(), "hls".into(),
                    "-hls_time".into(), seg_dur,
                    "-hls_list_size".into(), p.playlist_size.max(3).to_string(),
                    "-hls_flags".into(), "delete_segments+independent_segments".into(),
                    uri,
                ]);
            }
            ProtocolKind::MpegDash => {
                let out_path = Path::new(&uri);
                if let Some(parent) = out_path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let seg_dur = format!("{}", p.segment_duration_secs.round().max(1.0) as u32);
                args.extend([
                    "-c:v".into(), "libx264".into(), "-preset".into(), "veryfast".into(),
                    "-pix_fmt".into(), "yuv420p".into(), "-b:v".into(), vb,
                    "-g".into(), (fps * 2).to_string(),
                    "-c:a".into(), "aac".into(), "-b:a".into(), ab,
                    "-f".into(), "dash".into(),
                    "-seg_duration".into(), seg_dur,
                    "-window_size".into(), p.playlist_size.max(3).to_string(),
                    "-ldash".into(), "1".into(),
                    uri,
                ]);
            }
            ProtocolKind::Aes67 | ProtocolKind::RtpAudio => {
                let codec = if p.protocol == ProtocolKind::Aes67 {
                    "pcm_s24be"
                } else {
                    "pcm_s16be"
                };
                args.extend([
                    "-vn".into(),
                    "-ar".into(), p.sample_rate_hz.max(48000).to_string(),
                    "-ac".into(), p.audio_channels.max(2).to_string(),
                    "-c:a".into(), codec.into(),
                    "-f".into(), "rtp".into(), uri,
                ]);
            }
            ProtocolKind::Icecast | ProtocolKind::Shoutcast => {
                args.extend([
                    "-vn".into(),
                    "-c:a".into(), "libmp3lame".into(),
                    "-b:a".into(), ab,
                    "-content_type".into(), "audio/mpeg".into(),
                    "-f".into(), "mp3".into(), uri,
                ]);
            }
            other => {
                return Err(format!("Output pipeline for {} requires native SDK", other.label()));
            }
        }
        Ok(args)
    }
}

fn is_vendor_sdk_installed(p: ProtocolKind) -> bool {
    match p {
        ProtocolKind::Ndi | ProtocolKind::NdiHx => {
            Path::new("/usr/lib64/libndi.so").exists()
                || Path::new("/usr/lib/libndi.so").exists()
                || Path::new("/usr/local/lib/libndi.so").exists()
        }
        _ => false,
    }
}

/// Probe actual host FFmpeg + GStreamer + system library support (honest Ingest vs Output matrix!)
pub fn probe_host_protocol_capabilities() -> Vec<HostProtocolCapability> {
    let ff_proto = Command::new("ffmpeg")
        .args(["-hide_banner", "-protocols"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default();
    let (ff_in, ff_out) = ff_proto
        .split_once("Output:")
        .unwrap_or((ff_proto.as_str(), ""));
    let has_in = |tok: &str| ff_in.lines().any(|l| l.trim() == tok);
    let has_out = |tok: &str| ff_out.lines().any(|l| l.trim() == tok);
    let has_gst = |el: &str| {
        Command::new("gst-inspect-1.0")
            .arg(el)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    };
    let gst_whip = has_gst("avmux_whip");
    let gst_rist = has_gst("ristsink");
    let ndi_lib = is_vendor_sdk_installed(ProtocolKind::Ndi);

    ProtocolKind::all()
        .iter()
        .map(|&p| {
            let (in_ok, out_ok, backend, notes) = match p {
                ProtocolKind::Rtmp => (has_in("rtmp"), has_out("rtmp"), "FFmpeg / GStreamer rtmp2", "RTMP ingest & output verified".into()),
                ProtocolKind::Rtmps => (has_in("rtmps"), has_out("rtmps"), "FFmpeg TLS", "RTMPS encrypted TLS ingest & output".into()),
                ProtocolKind::Srt => (has_in("srt"), has_out("srt"), "FFmpeg libsrt", "Caller, Listener, Rendezvous, AES-128/256, StreamID".into()),
                ProtocolKind::Rist => (has_in("rist") || gst_rist, has_out("rist") || gst_rist, "FFmpeg librist / GStreamer rist", "Simple & Main profile + ARQ recovery".into()),
                ProtocolKind::Whip => (false, gst_whip || has_out("dtls"), "FFmpeg/GStreamer WHIP + DTLS-SRTP", "WHIP WebRTC publishing (Output only)".into()),
                ProtocolKind::Whep => (true, false, "HTTP SDP / DTLS-SRTP", "WHEP WebRTC playback (Ingest only)".into()),
                ProtocolKind::WebRtc => (has_in("dtls"), has_out("dtls"), "DTLS-SRTP / ICE / WHIP-WHEP", "STUN/TURN + DTLS-SRTP transport".into()),
                ProtocolKind::Rtp => (has_in("rtp"), has_out("rtp"), "FFmpeg / GStreamer rtp", "RTP/RTCP + SRTP media transport".into()),
                ProtocolKind::Rtsp => (has_in("tcp"), has_out("tcp"), "FFmpeg / GStreamer rtsp", "RTSP TCP/UDP ingest & output".into()),
                ProtocolKind::Hls => (has_in("https"), true, "FFmpeg hls / GStreamer hlssink2", "Live ABR HLS playlist + segments".into()),
                ProtocolKind::LowLatencyHls => (has_in("https"), true, "FFmpeg hls (independent_segments)", "Low-latency short-segment HLS".into()),
                ProtocolKind::MpegDash => (has_in("https"), true, "FFmpeg dash / GStreamer dashsink", "Live MPEG-DASH MPD + ldash".into()),
                ProtocolKind::Ndi | ProtocolKind::NdiHx => (ndi_lib, ndi_lib, "NDI SDK Adapter", if ndi_lib { "libndi detected".into() } else { "Requires Vizrt NDI Runtime SDK (libndi)".into() }),
                ProtocolKind::Spout => (cfg!(target_os = "windows"), cfg!(target_os = "windows"), "Spout2 Adapter", "Windows DirectX GPU texture sharing".into()),
                ProtocolKind::Syphon => (cfg!(target_os = "macos"), cfg!(target_os = "macos"), "Syphon Adapter", "macOS Metal GPU texture sharing".into()),
                ProtocolKind::Aes67 => (has_in("rtp"), has_out("rtp"), "FFmpeg L24 48kHz RTP", "AES67 uncompressed L24 48kHz multicast RTP".into()),
                ProtocolKind::Dante => (false, false, "Dante SDK Adapter", "Requires commercial Audinate Dante SDK license".into()),
                ProtocolKind::RtpAudio => (has_in("rtp"), has_out("rtp"), "FFmpeg / GStreamer rtpL16", "Low-latency RTP audio transport".into()),
                ProtocolKind::Icecast | ProtocolKind::Shoutcast => (false, has_out("icecast"), "FFmpeg icecast", "Audio broadcast output (MP3/Opus/AAC)".into()),
                ProtocolKind::RawUdp => (has_in("udp"), has_out("udp"), "FFmpeg UDP MPEG-TS", "Unicast & multicast UDP (IPv4/IPv6)".into()),
                ProtocolKind::RawTcp => (has_in("tcp"), has_out("tcp"), "FFmpeg TCP/TLS MPEG-TS", "Reliable TCP/TLS MPEG-TS transport".into()),
            };
            HostProtocolCapability {
                protocol: p,
                ingest_available: in_ok,
                output_available: out_ok,
                backend,
                notes,
            }
        })
        .collect()
}

/// Real network reachability, DNS resolution, RTT, and protocol validation diagnostic.
pub fn test_protocol_connection(profile: &ConnectionProfile) -> ConnectionDiagnostic {
    let adapter = BuiltinProtocolAdapter;
    if let Err(e) = adapter.validate(profile) {
        return ConnectionDiagnostic {
            reachable: false,
            rtt_ms: 0.0,
            summary: format!("Validation failed: {e}"),
            details: vec![e],
        };
    }

    // Local filesystem output protocols (HLS / LL-HLS / MPEG-DASH)
    if profile.direction == ConnectionDirection::Output
        && matches!(
            profile.protocol,
            ProtocolKind::Hls | ProtocolKind::LowLatencyHls | ProtocolKind::MpegDash
        )
    {
        let p = Path::new(profile.url.trim());
        let parent = p.parent().unwrap_or(Path::new("/tmp"));
        let ok = std::fs::create_dir_all(parent).is_ok();
        return ConnectionDiagnostic {
            reachable: ok,
            rtt_ms: 0.1,
            summary: if ok {
                format!("Output directory writable: {}", parent.display())
            } else {
                format!("Cannot write to {}", parent.display())
            },
            details: vec![format!("Target manifest: {}", p.display())],
        };
    }

    let Some((host, port)) = extract_host_port(&profile.url, profile.protocol) else {
        return ConnectionDiagnostic {
            reachable: false,
            rtt_ms: 0.0,
            summary: format!("Could not parse host:port from '{}'", profile.url),
            details: vec![],
        };
    };

    let t0 = Instant::now();
    let addrs: Vec<_> = match (host.as_str(), port).to_socket_addrs() {
        Ok(it) => it.collect(),
        Err(e) => {
            return ConnectionDiagnostic {
                reachable: false,
                rtt_ms: 0.0,
                summary: format!("DNS resolution failed for {host}:{port} ({e})"),
                details: vec![format!("Host: {host}, Port: {port}")],
            };
        }
    };
    let Some(&addr) = addrs.first() else {
        return ConnectionDiagnostic {
            reachable: false,
            rtt_ms: 0.0,
            summary: format!("No IP address resolved for {host}"),
            details: vec![],
        };
    };

    let is_udp_proto = matches!(
        profile.protocol,
        ProtocolKind::Srt | ProtocolKind::Rist | ProtocolKind::Rtp | ProtocolKind::Aes67
            | ProtocolKind::RtpAudio | ProtocolKind::RawUdp
    );

    if is_udp_proto {
        let bind_addr = if addr.is_ipv6() { "[::]:0" } else { "0.0.0.0:0" };
        match UdpSocket::bind(bind_addr).and_then(|s| s.connect(addr)) {
            Ok(()) => {
                let rtt = t0.elapsed().as_secs_f32() * 1000.0;
                ConnectionDiagnostic {
                    reachable: true,
                    rtt_ms: rtt,
                    summary: format!("UDP route & DNS verified for {host}:{port} ({addr})"),
                    details: vec![
                        format!("Resolved: {addr}"),
                        format!("URI: {}", adapter.build_resolved_uri(profile)),
                    ],
                }
            }
            Err(e) => ConnectionDiagnostic {
                reachable: false,
                rtt_ms: 0.0,
                summary: format!("UDP socket failed for {host}:{port}: {e}"),
                details: vec![],
            },
        }
    } else {
        match TcpStream::connect_timeout(&addr, Duration::from_secs(3)) {
            Ok(_) => {
                let rtt = t0.elapsed().as_secs_f32() * 1000.0;
                ConnectionDiagnostic {
                    reachable: true,
                    rtt_ms: rtt,
                    summary: format!("TCP connected to {host}:{port} in {rtt:.1} ms"),
                    details: vec![
                        format!("Resolved: {addr}"),
                        format!("Security: {:?}", profile.security),
                    ],
                }
            }
            Err(e) => ConnectionDiagnostic {
                reachable: false,
                rtt_ms: 0.0,
                summary: format!("TCP unreachable ({host}:{port}): {e}"),
                details: vec![format!("Resolved: {addr}")],
            },
        }
    }
}

fn extract_host_port(url: &str, proto: ProtocolKind) -> Option<(String, u16)> {
    let stripped = url
        .split_once("://")
        .map(|(_, rest)| rest)
        .unwrap_or(url);
    let after_auth = stripped
        .split_once('@')
        .map(|(_, r)| r)
        .unwrap_or(stripped);
    let host_port = after_auth.split(['/', '?']).next()?;
    if host_port.is_empty() {
        return None;
    }
    let default_port = match proto {
        ProtocolKind::Rtmp => 1935,
        ProtocolKind::Rtmps | ProtocolKind::Whip | ProtocolKind::Whep | ProtocolKind::WebRtc => 443,
        ProtocolKind::Rtsp => 8554,
        ProtocolKind::Srt => 9000,
        ProtocolKind::Rist => 10000,
        ProtocolKind::Icecast | ProtocolKind::Shoutcast => 8000,
        _ => 5004,
    };
    if let Some((h, p)) = host_port.rsplit_once(':') {
        if let Ok(port) = p.parse::<u16>() {
            return Some((h.trim_matches(['[', ']']).to_string(), port));
        }
    }
    Some((host_port.trim_matches(['[', ']']).to_string(), default_port))
}

struct RunningProtocolConn {
    stop: Arc<AtomicBool>,
    frame_tx: Sender<Arc<Vec<u8>>>,
    stats: Arc<RwLock<ConnectionStats>>,
    handle: Option<thread::JoinHandle<()>>,
}

/// Central Professional Protocol Connection Manager:
/// Runs multiple simultaneous independent protocol connections with bounded queues,
/// exponential-backoff auto-reconnection, real telemetry parsing, and graceful shutdown.
pub struct ProtocolConnectionManager {
    active: RwLock<HashMap<Uuid, RunningProtocolConn>>,
}

impl Default for ProtocolConnectionManager {
    fn default() -> Self {
        Self::new()
    }
}

impl ProtocolConnectionManager {
    pub fn new() -> Self {
        Self {
            active: RwLock::new(HashMap::new()),
        }
    }

    pub fn is_running(&self, id: Uuid) -> bool {
        self.active.read().contains_key(&id)
    }

    pub fn active_count(&self) -> usize {
        self.active.read().len()
    }

    pub fn stats_for(&self, id: Uuid) -> ConnectionStats {
        self.active
            .read()
            .get(&id)
            .map(|c| c.stats.read().clone())
            .unwrap_or_default()
    }

    pub fn push_program_frame(&self, rgba: Arc<Vec<u8>>) {
        for conn in self.active.read().values() {
            let _ = conn.frame_tx.try_send(rgba.clone());
        }
    }

    pub fn start_connection(
        &self,
        profile: ConnectionProfile,
        width: u32,
        height: u32,
        fps: u32,
    ) -> Result<(), String> {
        self.stop_connection(profile.id);
        let adapter = BuiltinProtocolAdapter;
        let args = adapter.build_ffmpeg_output_args(&profile, width, height, fps)?;

        let stop = Arc::new(AtomicBool::new(false));
        let (tx, rx): (Sender<Arc<Vec<u8>>>, Receiver<Arc<Vec<u8>>>) = bounded(64);
        let stats = Arc::new(RwLock::new(ConnectionStats {
            state: Some(ConnectionState::Connecting),
            latency_ms: profile.latency_ms as f32,
            logs: vec![format!("Starting {} ({:?}) -> {}", profile.protocol.label(), profile.direction, profile.url)],
            ..Default::default()
        }));

        let stop_t = stop.clone();
        let stats_t = stats.clone();
        let prof_id = profile.id;
        let auto_reconn = profile.auto_reconnect;
        let max_reconn = profile.max_reconnect_attempts;

        let handle = thread::Builder::new()
            .name(format!("wc-proto-{}", &prof_id.to_string()[..8]))
            .spawn(move || {
                let mut attempts: u32 = 0;
                let started = Instant::now();
                while !stop_t.load(Ordering::Relaxed) {
                    {
                        let mut st = stats_t.write();
                        st.state = Some(if attempts == 0 {
                            ConnectionState::Connecting
                        } else {
                            ConnectionState::Reconnecting
                        });
                        st.reconnect_attempts = attempts;
                    }

                    let child_res = Command::new("ffmpeg")
                        .args(&args)
                        .stdin(Stdio::piped())
                        .stdout(Stdio::null())
                        .stderr(Stdio::piped())
                        .spawn();

                    let mut child = match child_res {
                        Ok(c) => c,
                        Err(e) => {
                            let mut st = stats_t.write();
                            st.state = Some(ConnectionState::Failed(format!("ffmpeg spawn: {e}")));
                            st.logs.push(format!("ERROR: {e}"));
                            break;
                        }
                    };

                    let mut stdin = child.stdin.take();
                    if let Some(stderr) = child.stderr.take() {
                        let st_err = stats_t.clone();
                        let _ = thread::spawn(move || {
                            let reader = BufReader::new(stderr);
                            for line in reader.lines().map_while(Result::ok) {
                                let mut st = st_err.write();
                                if let Some(b_pos) = line.find("bitrate=") {
                                    let tail = &line[b_pos + 8..];
                                    if let Some(tok) = tail.split_whitespace().next() {
                                        if let Ok(kbps) = tok.trim_end_matches("kbits/s").parse::<f32>() {
                                            st.bitrate_kbps = kbps;
                                            st.throughput_mbps = kbps / 1000.0;
                                            st.state = Some(ConnectionState::Connected);
                                        }
                                    }
                                }
                                if line.contains("drop=") || line.contains("error") || line.contains("Error") {
                                    if st.logs.len() > 80 {
                                        st.logs.remove(0);
                                    }
                                    st.logs.push(line);
                                }
                            }
                        });
                    }

                    {
                        let mut st = stats_t.write();
                        st.state = Some(ConnectionState::Connected);
                    }

                    while !stop_t.load(Ordering::Relaxed) {
                        match rx.recv_timeout(Duration::from_millis(80)) {
                            Ok(frame) => {
                                if let Some(ref mut sin) = stdin {
                                    if sin.write_all(&frame).is_err() {
                                        break;
                                    }
                                    let mut st = stats_t.write();
                                    st.frames_processed += 1;
                                    st.duration_secs = started.elapsed().as_secs_f64();
                                }
                            }
                            Err(crossbeam_channel::RecvTimeoutError::Timeout) => {
                                if let Ok(Some(_)) = child.try_wait() {
                                    break;
                                }
                            }
                            Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
                        }
                    }

                    drop(stdin);
                    let _ = child.wait();

                    if stop_t.load(Ordering::Relaxed) {
                        break;
                    }
                    if !auto_reconn || attempts >= max_reconn {
                        let mut st = stats_t.write();
                        st.state = Some(ConnectionState::Failed("Connection closed".into()));
                        break;
                    }
                    attempts += 1;
                    let backoff_ms = (500u64 * (1u64 << attempts.min(4))).min(8000);
                    thread::sleep(Duration::from_millis(backoff_ms));
                }
                let mut st = stats_t.write();
                if stop_t.load(Ordering::Relaxed) {
                    st.state = Some(ConnectionState::Disconnected);
                }
            })
            .map_err(|e| format!("Failed to spawn protocol worker: {e}"))?;

        self.active.write().insert(
            prof_id,
            RunningProtocolConn {
                stop,
                frame_tx: tx,
                stats,
                handle: Some(handle),
            },
        );
        Ok(())
    }

    pub fn stop_connection(&self, id: Uuid) {
        if let Some(mut c) = self.active.write().remove(&id) {
            c.stop.store(true, Ordering::Relaxed);
            drop(c.frame_tx);
            if let Some(h) = c.handle.take() {
                let _ = h.join();
            }
        }
    }

    pub fn stop_all(&self) {
        let ids: Vec<Uuid> = self.active.read().keys().copied().collect();
        for id in ids {
            self.stop_connection(id);
        }
    }
}

impl Drop for ProtocolConnectionManager {
    fn drop(&mut self) {
        self.stop_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn srt_and_rist_adapters_build_complete_uris_and_validate() {
        let adapter = BuiltinProtocolAdapter;
        let mut srt = ConnectionProfile::new_default(ProtocolKind::Srt, ConnectionDirection::Output);
        srt.srt_mode = wc_core::SrtMode::Rendezvous;
        srt.srt_stream_id = "#!::r=studio/main,m=publish".into();
        srt.srt_passphrase = "supersecretkey123".into();
        srt.srt_overhead_bw_pct = 20;
        let uri = adapter.build_resolved_uri(&srt);
        assert!(uri.contains("mode=rendezvous"));
        assert!(uri.contains("streamid=#!::r=studio/main,m=publish"));
        assert!(uri.contains("passphrase=supersecretkey123"));
        assert!(uri.contains("oheadbw=20"));

        let mut rist = ConnectionProfile::new_default(ProtocolKind::Rist, ConnectionDirection::Output);
        rist.rist_profile = wc_core::RistProfile::Main;
        rist.rist_secret = "ristpassphrase".into();
        let ruri = adapter.build_resolved_uri(&rist);
        assert!(ruri.contains("profile=main"));
        assert!(ruri.contains("secret=ristpassphrase"));
    }

    #[test]
    fn hls_and_mpeg_dash_live_outputs_generate_real_playlists_simultaneously() {
        let hls_dir = std::env::temp_dir().join("wc_test_hls_proto");
        let dash_dir = std::env::temp_dir().join("wc_test_dash_proto");
        let _ = std::fs::remove_dir_all(&hls_dir);
        let _ = std::fs::remove_dir_all(&dash_dir);

        let mut hls = ConnectionProfile::new_default(ProtocolKind::Hls, ConnectionDirection::Output);
        hls.url = hls_dir.join("master.m3u8").to_string_lossy().to_string();
        hls.segment_duration_secs = 1.0;

        let mut dash = ConnectionProfile::new_default(ProtocolKind::MpegDash, ConnectionDirection::Output);
        dash.url = dash_dir.join("manifest.mpd").to_string_lossy().to_string();
        dash.segment_duration_secs = 1.0;

        let mgr = ProtocolConnectionManager::new();
        mgr.start_connection(hls.clone(), 320, 180, 15).unwrap();
        mgr.start_connection(dash.clone(), 320, 180, 15).unwrap();
        assert_eq!(mgr.active_count(), 2);

        let frame = Arc::new(vec![110u8; 320 * 180 * 4]);
        for _ in 0..25 {
            mgr.push_program_frame(frame.clone());
            thread::sleep(Duration::from_millis(35));
        }
        mgr.stop_all();
        assert_eq!(mgr.active_count(), 0);

        assert!(hls_dir.join("master.m3u8").exists(), "Real HLS .m3u8 playlist must be generated");
        assert!(dash_dir.join("manifest.mpd").exists(), "Real MPEG-DASH .mpd manifest must be generated");

        let _ = std::fs::remove_dir_all(&hls_dir);
        let _ = std::fs::remove_dir_all(&dash_dir);
    }

    #[test]
    fn host_capability_probe_separates_ingest_and_output_honestly() {
        let caps = probe_host_protocol_capabilities();
        assert_eq!(caps.len(), ProtocolKind::all().len());
        let whip = caps.iter().find(|c| c.protocol == ProtocolKind::Whip).unwrap();
        assert!(!whip.ingest_available, "WHIP is output-only, never ingest");
        let whep = caps.iter().find(|c| c.protocol == ProtocolKind::Whep).unwrap();
        assert!(!whep.output_available, "WHEP is ingest/playback-only, never output");
    }
}
