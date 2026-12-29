use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ProtocolKind {
    // A. Streaming contribution and distribution
    Rtmp,
    Rtmps,
    Srt,
    Rist,
    WebRtc,
    Whip,
    Whep,
    Rtp,
    Rtsp,
    // B. Streaming playback and delivery
    Hls,
    LowLatencyHls,
    MpegDash,
    // C. Network video integration
    Ndi,
    NdiHx,
    Spout,
    Syphon,
    // D. Professional audio networking
    Aes67,
    Dante,
    RtpAudio,
    Icecast,
    Shoutcast,
    // E. Network transports
    RawUdp,
    RawTcp,
}

impl ProtocolKind {
    pub fn all() -> &'static [Self] {
        &[
            Self::Rtmp,
            Self::Rtmps,
            Self::Srt,
            Self::Rist,
            Self::WebRtc,
            Self::Whip,
            Self::Whep,
            Self::Rtp,
            Self::Rtsp,
            Self::Hls,
            Self::LowLatencyHls,
            Self::MpegDash,
            Self::Ndi,
            Self::NdiHx,
            Self::Spout,
            Self::Syphon,
            Self::Aes67,
            Self::Dante,
            Self::RtpAudio,
            Self::Icecast,
            Self::Shoutcast,
            Self::RawUdp,
            Self::RawTcp,
        ]
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Rtmp => "RTMP",
            Self::Rtmps => "RTMPS (TLS)",
            Self::Srt => "SRT (Secure Reliable Transport)",
            Self::Rist => "RIST (Reliable Internet Stream Transport)",
            Self::WebRtc => "WebRTC (DTLS-SRTP / ICE)",
            Self::Whip => "WHIP (WebRTC-HTTP Ingestion)",
            Self::Whep => "WHEP (WebRTC-HTTP Egress Playback)",
            Self::Rtp => "RTP / RTCP (SRTP)",
            Self::Rtsp => "RTSP (TCP/UDP)",
            Self::Hls => "HLS (Adaptive Bitrate)",
            Self::LowLatencyHls => "Low-Latency HLS (LL-HLS)",
            Self::MpegDash => "MPEG-DASH (Adaptive Bitrate)",
            Self::Ndi => "NDI (Network Device Interface)",
            Self::NdiHx => "NDI|HX (High Efficiency)",
            Self::Spout => "Spout (Windows GPU Texture Share)",
            Self::Syphon => "Syphon (macOS GPU Texture Share)",
            Self::Aes67 => "AES67 (L24 48kHz RTP Audio)",
            Self::Dante => "Dante (Audinate Licensed SDK)",
            Self::RtpAudio => "RTP Audio (Opus / PCM / L16)",
            Self::Icecast => "Icecast (Audio Broadcast)",
            Self::Shoutcast => "SHOUTcast (Audio Broadcast)",
            Self::RawUdp => "Raw MPEG-TS over UDP",
            Self::RawTcp => "Raw MPEG-TS over TCP/TLS",
        }
    }

    pub fn category(&self) -> &'static str {
        match self {
            Self::Rtmp | Self::Rtmps | Self::Srt | Self::Rist | Self::WebRtc | Self::Whip
            | Self::Whep | Self::Rtp | Self::Rtsp => "Contribution & Distribution",
            Self::Hls | Self::LowLatencyHls | Self::MpegDash => "Playback & Delivery (ABR)",
            Self::Ndi | Self::NdiHx | Self::Spout | Self::Syphon => "Network Video Integration",
            Self::Aes67 | Self::Dante | Self::RtpAudio | Self::Icecast | Self::Shoutcast => {
                "Professional Audio Networking"
            }
            Self::RawUdp | Self::RawTcp => "Raw Network Transport",
        }
    }

    /// Honest, direction-separated protocol capability specification (Ingest vs Output)
    pub fn supports_ingest(&self) -> bool {
        !matches!(self, Self::Whip | Self::Icecast | Self::Shoutcast)
    }

    pub fn supports_output(&self) -> bool {
        !matches!(self, Self::Whep)
    }

    pub fn requires_vendor_sdk(&self) -> Option<&'static str> {
        match self {
            Self::Ndi | Self::NdiHx => Some("Vizrt / NewTek NDI Runtime SDK (libndi)"),
            Self::Dante => Some("Audinate Dante Application Library (Commercial SDK)"),
            Self::Spout => Some("Windows DirectX / Spout2 SDK (Windows only)"),
            Self::Syphon => Some("macOS Metal / Syphon Framework (macOS only)"),
            _ => None,
        }
    }

    pub fn default_url(&self, dir: ConnectionDirection) -> &'static str {
        match (self, dir) {
            (Self::Rtmp, ConnectionDirection::Output) => "rtmp://127.0.0.1:1935/live",
            (Self::Rtmp, ConnectionDirection::Ingest) => "rtmp://127.0.0.1:1935/live/stream",
            (Self::Rtmps, _) => "rtmps://live-api-s.facebook.com:443/rtmp/",
            (Self::Srt, _) => "srt://127.0.0.1:9000",
            (Self::Rist, _) => "rist://127.0.0.1:10000",
            (Self::WebRtc | Self::Whip, _) => "https://127.0.0.1:8889/live/whip",
            (Self::Whep, _) => "https://127.0.0.1:8889/live/whep",
            (Self::Rtp, _) => "rtp://239.0.0.1:5004",
            (Self::Rtsp, _) => "rtsp://127.0.0.1:8554/live",
            (Self::Hls | Self::LowLatencyHls, ConnectionDirection::Output) => "/tmp/wirecast_hls/master.m3u8",
            (Self::Hls | Self::LowLatencyHls, ConnectionDirection::Ingest) => "https://example.com/live/master.m3u8",
            (Self::MpegDash, ConnectionDirection::Output) => "/tmp/wirecast_dash/manifest.mpd",
            (Self::MpegDash, ConnectionDirection::Ingest) => "https://example.com/live/manifest.mpd",
            (Self::Ndi | Self::NdiHx, _) => "ndi://STUDIO-PC/WirecastOut",
            (Self::Spout, _) => "spout://WirecastSpoutOut",
            (Self::Syphon, _) => "syphon://WirecastSyphonOut",
            (Self::Aes67, _) => "rtp://239.69.0.1:5004",
            (Self::Dante, _) => "dante://Studio-Main",
            (Self::RtpAudio, _) => "rtp://127.0.0.1:5006",
            (Self::Icecast, _) => "icecast://source:hackme@127.0.0.1:8000/live.mp3",
            (Self::Shoutcast, _) => "icecast://source:password@127.0.0.1:8000/stream",
            (Self::RawUdp, _) => "udp://239.0.0.1:1234",
            (Self::RawTcp, _) => "tcp://127.0.0.1:1234",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConnectionDirection {
    Ingest,
    Output,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SrtMode {
    Caller,
    Listener,
    Rendezvous,
}

impl SrtMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Caller => "caller",
            Self::Listener => "listener",
            Self::Rendezvous => "rendezvous",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RistProfile {
    Simple,
    Main,
}

impl RistProfile {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Simple => "simple",
            Self::Main => "main",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum IpVersion {
    Auto,
    IPv4,
    IPv6,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TransportSecurity {
    None,
    Tls,
    DtlsSrtp,
    SrtAes128,
    SrtAes256,
    RistAes128,
    RistAes256,
    Quic,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectionProfile {
    pub id: Uuid,
    pub name: String,
    pub protocol: ProtocolKind,
    pub direction: ConnectionDirection,
    pub url: String,
    pub stream_key: String,
    pub username: String,
    pub password: String,
    pub enabled: bool,
    pub auto_reconnect: bool,
    pub max_reconnect_attempts: u32,
    pub ip_version: IpVersion,
    pub security: TransportSecurity,
    pub verify_tls: bool,
    pub latency_ms: u32,
    pub buffer_kb: u32,
    pub video_bitrate_kbps: u32,
    pub audio_bitrate_kbps: u32,

    // SRT-specific
    pub srt_mode: SrtMode,
    pub srt_stream_id: String,
    pub srt_passphrase: String,
    pub srt_overhead_bw_pct: u32,
    pub srt_tlpktdrop: bool,

    // RIST-specific
    pub rist_profile: RistProfile,
    pub rist_secret: String,

    // WebRTC / WHIP / WHEP
    pub bearer_token: String,
    pub stun_server: String,
    pub turn_server: String,
    pub turn_username: String,
    pub turn_credential: String,

    // HLS / LL-HLS / MPEG-DASH
    pub segment_duration_secs: f32,
    pub playlist_size: u32,
    pub abr_enabled: bool,
    pub abr_renditions: Vec<(u32, u32, u32)>, // (width, height, video_kbps)

    // Audio Networking (AES67 / RTP Audio / Icecast / SHOUTcast)
    pub sample_rate_hz: u32,
    pub audio_channels: u8,
    pub icecast_mount: String,
}

impl ConnectionProfile {
    pub fn new_default(protocol: ProtocolKind, direction: ConnectionDirection) -> Self {
        let sec = match protocol {
            ProtocolKind::Rtmps => TransportSecurity::Tls,
            ProtocolKind::WebRtc | ProtocolKind::Whip | ProtocolKind::Whep => {
                TransportSecurity::DtlsSrtp
            }
            ProtocolKind::Srt => TransportSecurity::SrtAes128,
            ProtocolKind::Rist => TransportSecurity::RistAes128,
            _ => TransportSecurity::None,
        };
        Self {
            id: Uuid::new_v4(),
            name: format!("{} ({direction:?})", protocol.label()),
            protocol,
            direction,
            url: protocol.default_url(direction).into(),
            stream_key: String::new(),
            username: String::new(),
            password: String::new(),
            enabled: true,
            auto_reconnect: true,
            max_reconnect_attempts: 10,
            ip_version: IpVersion::Auto,
            security: sec,
            verify_tls: true,
            latency_ms: match protocol {
                ProtocolKind::Srt => 120,
                ProtocolKind::Rist => 200,
                ProtocolKind::WebRtc | ProtocolKind::Whip | ProtocolKind::Whep => 60,
                ProtocolKind::LowLatencyHls => 1500,
                _ => 250,
            },
            buffer_kb: 2048,
            video_bitrate_kbps: 4500,
            audio_bitrate_kbps: 192,
            srt_mode: SrtMode::Caller,
            srt_stream_id: String::new(),
            srt_passphrase: String::new(),
            srt_overhead_bw_pct: 25,
            srt_tlpktdrop: true,
            rist_profile: RistProfile::Main,
            rist_secret: String::new(),
            bearer_token: String::new(),
            stun_server: "stun:stun.l.google.com:19302".into(),
            turn_server: String::new(),
            turn_username: String::new(),
            turn_credential: String::new(),
            segment_duration_secs: if protocol == ProtocolKind::LowLatencyHls {
                1.0
            } else {
                4.0
            },
            playlist_size: 6,
            abr_enabled: matches!(
                protocol,
                ProtocolKind::Hls | ProtocolKind::LowLatencyHls | ProtocolKind::MpegDash
            ),
            abr_renditions: vec![(1280, 720, 4000), (854, 480, 1800)],
            sample_rate_hz: 48_000,
            audio_channels: 2,
            icecast_mount: "/live.mp3".into(),
        }
    }

    pub fn profiles_storage_path() -> PathBuf {
        let base = dirs::data_local_dir().unwrap_or_else(|| PathBuf::from("/tmp"));
        let dir = base.join("wirecast-rs");
        let _ = std::fs::create_dir_all(&dir);
        dir.join("protocol_profiles.json")
    }

    pub fn load_all() -> Vec<Self> {
        let p = Self::profiles_storage_path();
        if let Ok(raw) = std::fs::read_to_string(&p) {
            if let Ok(list) = serde_json::from_str::<Vec<Self>>(&raw) {
                if !list.is_empty() {
                    return list;
                }
            }
        }
        vec![
            Self::new_default(ProtocolKind::Srt, ConnectionDirection::Output),
            Self::new_default(ProtocolKind::Rtmps, ConnectionDirection::Output),
            Self::new_default(ProtocolKind::Rist, ConnectionDirection::Output),
            Self::new_default(ProtocolKind::Whip, ConnectionDirection::Output),
            Self::new_default(ProtocolKind::Hls, ConnectionDirection::Output),
            Self::new_default(ProtocolKind::MpegDash, ConnectionDirection::Output),
            Self::new_default(ProtocolKind::Aes67, ConnectionDirection::Output),
        ]
    }

    pub fn save_all(list: &[Self]) -> Result<(), String> {
        let p = Self::profiles_storage_path();
        let json = serde_json::to_string_pretty(list).map_err(|e| e.to_string())?;
        std::fs::write(&p, json).map_err(|e| e.to_string())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConnectionState {
    Disconnected,
    Connecting,
    Connected,
    Unstable,
    Reconnecting,
    Failed(String),
}

impl ConnectionState {
    pub fn label(&self) -> String {
        match self {
            Self::Disconnected => "Disconnected".into(),
            Self::Connecting => "Connecting".into(),
            Self::Connected => "Connected".into(),
            Self::Unstable => "Unstable".into(),
            Self::Reconnecting => "Reconnecting".into(),
            Self::Failed(e) => format!("Failed: {e}"),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct ConnectionStats {
    pub state: Option<ConnectionState>,
    pub bitrate_kbps: f32,
    pub packet_loss_pct: f32,
    pub jitter_ms: f32,
    pub latency_ms: f32,
    pub rtt_ms: f32,
    pub duration_secs: f64,
    pub reconnect_attempts: u32,
    pub throughput_mbps: f32,
    pub frames_processed: u64,
    pub logs: Vec<String>,
}
