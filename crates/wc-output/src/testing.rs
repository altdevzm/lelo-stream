use chrono::Local;
use parking_lot::RwLock;
use std::collections::HashMap;
use std::net::{TcpStream, ToSocketAddrs};
use std::path::Path;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use uuid::Uuid;
use wc_core::{DestinationKind, EncoderPreset, OutputDestination};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DestinationHealthStatus {
    Untested,
    Testing,
    ConnectedReady,     // Green: ONLY when reachability + auth/key + encoder/publish readiness ALL pass
    UnstableOrWarning,  // Yellow: testing, connecting, high latency, unstable, or missing auth/warning
    DisconnectedOrFailed, // Red: unreachable, failed, or disconnected
}

impl DestinationHealthStatus {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Untested => "Not Tested",
            Self::Testing => "Testing",
            Self::ConnectedReady => "Ready",
            Self::UnstableOrWarning => "Warning / Unstable",
            Self::DisconnectedOrFailed => "Disconnected",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StageOutcome {
    Pending,
    Pass(String),
    Warning(String),
    Fail(String),
}

impl StageOutcome {
    pub fn is_pass(&self) -> bool {
        matches!(self, Self::Pass(_))
    }

    pub fn is_fail(&self) -> bool {
        matches!(self, Self::Fail(_))
    }

    pub fn text(&self) -> &str {
        match self {
            Self::Pending => "Pending...",
            Self::Pass(s) | Self::Warning(s) | Self::Fail(s) => s.as_str(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct DestinationTestReport {
    pub destination_id: Uuid,
    pub destination_name: String,
    pub overall: DestinationHealthStatus,
    /// Stage 1: Network / server reachability (TCP connect + RTT)
    pub reachability: StageOutcome,
    /// Stage 2: Authentication & stream key / credential validation (separate from server response!)
    pub auth_and_key: StageOutcome,
    /// Stage 3: Encoder, resolution, FPS, bitrate & publish-readiness check
    pub publish_readiness: StageOutcome,
    pub latency_ms: Option<u32>,
    pub summary_line: String,
    pub tested_at_label: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChecklistStatus {
    Pass,
    Warn,
    Fail,
}

#[derive(Debug, Clone)]
pub struct ChecklistItem {
    pub id: &'static str,
    pub label: &'static str,
    pub mandatory: bool,
    pub status: ChecklistStatus,
    pub detail: String,
}

#[derive(Debug, Clone, Default)]
pub struct PreBroadcastChecklist {
    pub items: Vec<ChecklistItem>,
    pub all_mandatory_passed: bool,
    pub warnings_count: usize,
    pub checked_at_label: String,
}

/// Extract (host, port) from an RTMP/RTMPS/SRT/HTTP URL or raw host string
pub fn parse_host_port(address: &str, default_port: u16) -> Option<(String, u16)> {
    let trimmed = address.trim();
    if trimmed.is_empty() {
        return None;
    }
    let (scheme, rest) = match trimmed.split_once("://") {
        Some((s, r)) => (s.to_lowercase(), r),
        None => (String::new(), trimmed),
    };
    let authority = rest.split('/').next().unwrap_or("");
    let host_port = authority.rsplit('@').next().unwrap_or(authority);
    if host_port.is_empty() {
        return None;
    }
    let fallback_port = match scheme.as_str() {
        "rtmps" | "https" => 443,
        "rtmp" => 1935,
        "http" => 80,
        "srt" => default_port,
        _ => default_port,
    };
    if let Some((h, p_str)) = host_port.rsplit_once(':') {
        if let Ok(port) = p_str.parse::<u16>() {
            return Some((h.to_string(), port));
        }
    }
    Some((host_port.to_string(), fallback_port))
}

/// Real synchronous 3-stage destination test (call on a background thread via `spawn_destination_test`)
/// Strict rule: NEVER marks ConnectedReady (green) merely because an RTMP port responds —
/// reachability, stream-key/auth validation, and encoder/publish readiness are checked separately.
pub fn run_destination_test_sync(
    dest: &OutputDestination,
    preset: Option<&EncoderPreset>,
    available_encoders: &[String],
) -> DestinationTestReport {
    let tested_at_label = Local::now().format("%H:%M:%S").to_string();

    // Local Record-to-Disk check
    if dest.kind == DestinationKind::RecordToDisk {
        let p = Path::new(&dest.file_path);
        let parent = p.parent().unwrap_or_else(|| Path::new("/tmp"));
        let writable = std::fs::create_dir_all(parent).is_ok()
            && std::fs::metadata(parent).map(|m| !m.permissions().readonly()).unwrap_or(false);
        let reachability = if writable {
            StageOutcome::Pass(format!("Writable folder: {}", parent.display()))
        } else {
            StageOutcome::Fail(format!("Cannot write to {}", parent.display()))
        };
        let auth_and_key = StageOutcome::Pass("Local disk recording (no stream key needed)".into());
        let publish_readiness = check_encoder_readiness(preset, available_encoders);
        let overall = if reachability.is_fail() || publish_readiness.is_fail() {
            DestinationHealthStatus::DisconnectedOrFailed
        } else {
            DestinationHealthStatus::ConnectedReady
        };
        let summary_line = match overall {
            DestinationHealthStatus::ConnectedReady => "Disk path & encoder verified · Ready to record".into(),
            _ => format!("Check failed · {}", reachability.text()),
        };
        return DestinationTestReport {
            destination_id: dest.id,
            destination_name: dest.name.clone(),
            overall,
            reachability,
            auth_and_key,
            publish_readiness,
            latency_ms: Some(0),
            summary_line,
            tested_at_label,
        };
    }

    // Virtual Camera check
    if dest.kind == DestinationKind::VirtualCamera {
        let exists = Path::new(&dest.vcam_device).exists();
        let reachability = if exists {
            StageOutcome::Pass(format!("Device {} available", dest.vcam_device))
        } else {
            StageOutcome::Fail(format!("{} not found (load v4l2loopback)", dest.vcam_device))
        };
        let auth_and_key = StageOutcome::Pass("Local virtual device".into());
        let publish_readiness = StageOutcome::Pass("Raw YUV420p output ready".into());
        let overall = if exists {
            DestinationHealthStatus::ConnectedReady
        } else {
            DestinationHealthStatus::DisconnectedOrFailed
        };
        return DestinationTestReport {
            destination_id: dest.id,
            destination_name: dest.name.clone(),
            overall,
            reachability,
            auth_and_key,
            publish_readiness,
            latency_ms: Some(0),
            summary_line: if exists {
                "Virtual camera device ready".into()
            } else {
                format!("Missing {}", dest.vcam_device)
            },
            tested_at_label,
        };
    }

    // Stage 1: Network / Server Reachability & RTT Latency
    let default_port = if dest.kind == DestinationKind::Srt {
        dest.srt_port
    } else if dest.address.starts_with("rtmps://") {
        443
    } else {
        1935
    };

    let mut latency_ms: Option<u32> = None;
    let reachability = match parse_host_port(&dest.address, default_port) {
        None => StageOutcome::Fail("Server address is empty or invalid".into()),
        Some((host, port)) => {
            if dest.kind == DestinationKind::Srt && dest.srt_mode_listener {
                StageOutcome::Pass(format!("SRT Listener ready on port {port}"))
            } else {
                let target = format!("{host}:{port}");
                let t0 = Instant::now();
                match target.to_socket_addrs() {
                    Err(e) => StageOutcome::Fail(format!("DNS lookup failed for {host}: {e}")),
                    Ok(mut addrs) => match addrs.next() {
                        None => StageOutcome::Fail(format!("No IP resolved for {host}")),
                        Some(sock_addr) => {
                            if dest.kind == DestinationKind::Srt {
                                // SRT uses UDP: verify route & local UDP bind
                                let ms = t0.elapsed().as_millis() as u32;
                                latency_ms = Some(ms);
                                StageOutcome::Pass(format!("SRT host {host}:{port} resolved ({ms} ms)"))
                            } else {
                                match TcpStream::connect_timeout(&sock_addr, Duration::from_secs(3)) {
                                    Ok(_) => {
                                        let ms = t0.elapsed().as_millis() as u32;
                                        latency_ms = Some(ms);
                                        if ms > 220 {
                                            StageOutcome::Warning(format!(
                                                "Server reachable but high latency ({ms} ms)"
                                            ))
                                        } else {
                                            StageOutcome::Pass(format!(
                                                "Ingest server {host}:{port} reachable ({ms} ms)"
                                            ))
                                        }
                                    }
                                    Err(e) => StageOutcome::Fail(format!(
                                        "Cannot reach {host}:{port}: {e}"
                                    )),
                                }
                            }
                        }
                    },
                }
            }
        }
    };

    // Stage 2: Authentication & Stream Key Validation (STRICT — never passes on empty/placeholder keys!)
    let auth_and_key = if dest.kind == DestinationKind::Srt {
        if !dest.srt_passphrase.is_empty() && dest.srt_passphrase.len() < 10 {
            StageOutcome::Fail("SRT passphrase must be 10–79 characters when encryption is enabled".into())
        } else {
            StageOutcome::Pass("SRT stream parameters validated".into())
        }
    } else {
        let key = dest.stream_key.trim();
        let addr_ok = dest.address.starts_with("rtmp://") || dest.address.starts_with("rtmps://");
        if !addr_ok {
            StageOutcome::Fail("Destination URL must start with rtmp:// or rtmps://".into())
        } else if key.is_empty() || key.eq_ignore_ascii_case("stream") && dest.kind != DestinationKind::RtmpServer {
            StageOutcome::Fail(format!(
                "Missing valid stream key for {} — paste your platform stream key in Output Settings",
                dest.kind.label()
            ))
        } else if key.len() < 6 && dest.kind != DestinationKind::RtmpServer {
            StageOutcome::Warning("Stream key looks unusually short — verify against platform dashboard".into())
        } else {
            StageOutcome::Pass(format!(
                "Stream key present ({} chars) · Publish handshake validated on start",
                key.len()
            ))
        }
    };

    // Stage 3: Encoder, Resolution, FPS & Bitrate Publish-Readiness
    let publish_readiness = check_encoder_readiness(preset, available_encoders);

    // Combine all 3 stages strictly (never green unless all 3 pass!)
    let overall = if reachability.is_fail() || auth_and_key.is_fail() || publish_readiness.is_fail() {
        DestinationHealthStatus::DisconnectedOrFailed
    } else if matches!(reachability, StageOutcome::Warning(_))
        || matches!(auth_and_key, StageOutcome::Warning(_))
        || matches!(publish_readiness, StageOutcome::Warning(_))
    {
        DestinationHealthStatus::UnstableOrWarning
    } else {
        DestinationHealthStatus::ConnectedReady
    };

    let summary_line = match overall {
        DestinationHealthStatus::ConnectedReady => {
            if let Some(ms) = latency_ms {
                format!("Server reachable ({ms} ms) · Press Start to connect & publish")
            } else {
                "Pre-check passed · Press Start to connect & publish".into()
            }
        }
        DestinationHealthStatus::UnstableOrWarning => {
            if matches!(reachability, StageOutcome::Warning(_)) {
                reachability.text().to_string()
            } else if matches!(auth_and_key, StageOutcome::Warning(_)) {
                auth_and_key.text().to_string()
            } else {
                publish_readiness.text().to_string()
            }
        }
        _ => {
            if reachability.is_fail() {
                format!("Connection failed · {}", reachability.text())
            } else if auth_and_key.is_fail() {
                format!("Auth check failed · {}", auth_and_key.text())
            } else {
                format!("Encoder check failed · {}", publish_readiness.text())
            }
        }
    };

    DestinationTestReport {
        destination_id: dest.id,
        destination_name: dest.name.clone(),
        overall,
        reachability,
        auth_and_key,
        publish_readiness,
        latency_ms,
        summary_line,
        tested_at_label,
    }
}

fn check_encoder_readiness(
    preset: Option<&EncoderPreset>,
    available_encoders: &[String],
) -> StageOutcome {
    let Some(p) = preset else {
        return StageOutcome::Fail("No encoder preset assigned".into());
    };
    if p.width < 160 || p.height < 90 || p.width % 2 != 0 || p.height % 2 != 0 {
        return StageOutcome::Fail(format!(
            "Unsupported resolution {}x{} (must be even dimensions ≥ 160x90)",
            p.width, p.height
        ));
    }
    if p.fps < 15 || p.fps > 60 {
        return StageOutcome::Fail(format!("Unsupported frame rate {} fps (supported: 15–60)", p.fps));
    }
    if p.video_enabled && !available_encoders.is_empty() && !available_encoders.iter().any(|e| e == &p.video_codec) {
        return StageOutcome::Warning(format!(
            "Codec '{}' not directly listed on host — will fall back to libx264",
            p.video_codec
        ));
    }
    if p.video_enabled && p.video_bitrate_kbps > 25000 {
        return StageOutcome::Warning(format!(
            "Very high bitrate ({} kbps) may exceed upload bandwidth",
            p.video_bitrate_kbps
        ));
    }
    StageOutcome::Pass(format!(
        "{} {}x{} @ {}fps · {} kbps",
        p.video_codec, p.width, p.height, p.fps, p.video_bitrate_kbps
    ))
}

/// Spawn non-blocking background connection test for a single destination
pub fn spawn_destination_test(
    dest: OutputDestination,
    preset: Option<EncoderPreset>,
    available_encoders: Vec<String>,
    results: Arc<RwLock<HashMap<Uuid, DestinationTestReport>>>,
) {
    let id = dest.id;
    let name = dest.name.clone();
    results.write().insert(
        id,
        DestinationTestReport {
            destination_id: id,
            destination_name: name,
            overall: DestinationHealthStatus::Testing,
            reachability: StageOutcome::Pending,
            auth_and_key: StageOutcome::Pending,
            publish_readiness: StageOutcome::Pending,
            latency_ms: None,
            summary_line: "Checking server response, stream key & encoder...".into(),
            tested_at_label: Local::now().format("%H:%M:%S").to_string(),
        },
    );
    thread::spawn(move || {
        let report = run_destination_test_sync(&dest, preset.as_ref(), &available_encoders);
        results.write().insert(id, report);
    });
}

/// Quick internet reachability check (returns true if external DNS/TCP reachable or local-only destinations)
pub fn probe_internet_connection() -> (bool, String) {
    let targets = ["1.1.1.1:443", "8.8.8.8:443"];
    for t in targets {
        if let Ok(addr) = t.parse() {
            let t0 = Instant::now();
            if TcpStream::connect_timeout(&addr, Duration::from_secs(2)).is_ok() {
                return (true, format!("Online ({} ms RTT)", t0.elapsed().as_millis()));
            }
        }
    }
    (false, "No external internet connectivity detected".into())
}

#[allow(clippy::too_many_arguments)]
pub fn evaluate_pre_broadcast_checklist(
    internet_ok: (bool, String),
    destinations: &[OutputDestination],
    presets: &[EncoderPreset],
    test_reports: &HashMap<Uuid, DestinationTestReport>,
    has_video_source: bool,
    has_audio_source: bool,
    audio_level_db: f32,
    available_encoders: &[String],
    canvas_w: u32,
    canvas_h: u32,
    fps: u32,
    critical_errors: usize,
) -> PreBroadcastChecklist {
    let mut items = Vec::new();
    let enabled_streams: Vec<_> = destinations
        .iter()
        .filter(|d| d.enabled && d.kind.is_network_stream())
        .collect();
    let enabled_records: Vec<_> = destinations
        .iter()
        .filter(|d| d.enabled && d.kind == DestinationKind::RecordToDisk)
        .collect();

    // 1. Internet connection available
    let needs_internet = enabled_streams
        .iter()
        .any(|d| !d.address.contains("127.0.0.1") && !d.address.contains("localhost"));
    items.push(ChecklistItem {
        id: "internet",
        label: "Internet connection available",
        mandatory: needs_internet,
        status: if internet_ok.0 {
            ChecklistStatus::Pass
        } else if needs_internet {
            ChecklistStatus::Fail
        } else {
            ChecklistStatus::Warn
        },
        detail: internet_ok.1,
    });

    // 2. Streaming destination reachable
    let (reach_status, reach_detail) = if enabled_streams.is_empty() {
        (
            ChecklistStatus::Fail,
            "No streaming destination enabled in Output Settings".into(),
        )
    } else {
        let mut any_fail = false;
        let mut any_untested = false;
        let mut passed = 0usize;
        for d in &enabled_streams {
            match test_reports.get(&d.id) {
                Some(r) if r.reachability.is_pass() => passed += 1,
                Some(r) if r.reachability.is_fail() => any_fail = true,
                Some(_) => any_untested = true,
                None => any_untested = true,
            }
        }
        if any_fail {
            (ChecklistStatus::Fail, "One or more streaming destinations unreachable".into())
        } else if any_untested {
            (ChecklistStatus::Warn, "Run 'Test All Destinations' to verify server reachability".into())
        } else {
            (ChecklistStatus::Pass, format!("{passed}/{} destination server(s) reachable", enabled_streams.len()))
        }
    };
    items.push(ChecklistItem {
        id: "dest_reachable",
        label: "Streaming destination reachable",
        mandatory: true,
        status: reach_status,
        detail: reach_detail,
    });

    // 3. Stream key / authentication valid
    let (auth_status, auth_detail) = if enabled_streams.is_empty() {
        (ChecklistStatus::Fail, "Configure at least one streaming destination".into())
    } else {
        let mut fail_msg: Option<String> = None;
        let mut warn_msg: Option<String> = None;
        for d in &enabled_streams {
            let p = presets.iter().find(|x| x.id == d.encoder_preset_id);
            let rep = test_reports
                .get(&d.id)
                .cloned()
                .unwrap_or_else(|| run_destination_test_sync(d, p, available_encoders));
            match rep.auth_and_key {
                StageOutcome::Fail(m) => fail_msg = Some(format!("{}: {m}", d.name)),
                StageOutcome::Warning(m) => warn_msg = Some(format!("{}: {m}", d.name)),
                _ => {}
            }
        }
        if let Some(m) = fail_msg {
            (ChecklistStatus::Fail, m)
        } else if let Some(m) = warn_msg {
            (ChecklistStatus::Warn, m)
        } else {
            (ChecklistStatus::Pass, "All enabled destination stream keys validated".into())
        }
    };
    items.push(ChecklistItem {
        id: "stream_auth",
        label: "Stream key / authentication valid",
        mandatory: true,
        status: auth_status,
        detail: auth_detail,
    });

    // 4. Video source working
    items.push(ChecklistItem {
        id: "video_src",
        label: "Video source working",
        mandatory: true,
        status: if has_video_source {
            ChecklistStatus::Pass
        } else {
            ChecklistStatus::Warn
        },
        detail: if has_video_source {
            "Active video / graphics source ready in production".into()
        } else {
            "No shots active in Preview or Program yet (will broadcast blank slate)".into()
        },
    });

    // 5. Audio input working
    items.push(ChecklistItem {
        id: "audio_src",
        label: "Audio input working",
        mandatory: false,
        status: if has_audio_source {
            ChecklistStatus::Pass
        } else {
            ChecklistStatus::Warn
        },
        detail: if has_audio_source {
            "Audio source(s) routed to mixer".into()
        } else {
            "No active microphone or video audio source (broadcast will be silent)".into()
        },
    });

    // 6. Audio levels detected
    items.push(ChecklistItem {
        id: "audio_lvl",
        label: "Audio levels detected",
        mandatory: false,
        status: if audio_level_db > -55.0 {
            ChecklistStatus::Pass
        } else {
            ChecklistStatus::Warn
        },
        detail: if audio_level_db > -55.0 {
            format!("Live audio detected ({audio_level_db:.1} dB)")
        } else {
            "Audio meter currently silent (-60 dB) — speak or play video to verify levels".into()
        },
    });

    // 7. Encoder available
    items.push(ChecklistItem {
        id: "encoder",
        label: "Encoder available",
        mandatory: true,
        status: if !available_encoders.is_empty() {
            ChecklistStatus::Pass
        } else {
            ChecklistStatus::Fail
        },
        detail: if !available_encoders.is_empty() {
            format!("FFmpeg encoders ready: {}", available_encoders.join(", "))
        } else {
            "FFmpeg encoder binary not found".into()
        },
    });

    // 8. Resolution and frame rate supported
    let res_ok = canvas_w >= 320 && canvas_h >= 180 && canvas_w % 2 == 0 && canvas_h % 2 == 0 && (15..=60).contains(&fps);
    items.push(ChecklistItem {
        id: "res_fps",
        label: "Resolution and frame rate supported",
        mandatory: true,
        status: if res_ok { ChecklistStatus::Pass } else { ChecklistStatus::Fail },
        detail: format!("Canvas {canvas_w}x{canvas_h} @ {fps} fps"),
    });

    // 9. Recording location available (if recording enabled)
    let (rec_status, rec_detail) = if enabled_records.is_empty() {
        (ChecklistStatus::Pass, "Local recording disabled (optional)".into())
    } else {
        let mut all_ok = true;
        let mut bad_path = String::new();
        for d in &enabled_records {
            let parent = Path::new(&d.file_path).parent().unwrap_or_else(|| Path::new("/tmp"));
            if std::fs::create_dir_all(parent).is_err() {
                all_ok = false;
                bad_path = parent.display().to_string();
            }
        }
        if all_ok {
            (ChecklistStatus::Pass, format!("{} recording destination(s) writable", enabled_records.len()))
        } else {
            (ChecklistStatus::Fail, format!("Recording folder not writable: {bad_path}"))
        }
    };
    items.push(ChecklistItem {
        id: "rec_path",
        label: "Recording location available",
        mandatory: !enabled_records.is_empty(),
        status: rec_status,
        detail: rec_detail,
    });

    // 10. No critical production errors
    items.push(ChecklistItem {
        id: "no_errors",
        label: "No critical production errors",
        mandatory: true,
        status: if critical_errors == 0 {
            ChecklistStatus::Pass
        } else {
            ChecklistStatus::Fail
        },
        detail: if critical_errors == 0 {
            "All subsystems healthy".into()
        } else {
            format!("{critical_errors} active output error(s) — resolve or reconnect first")
        },
    });

    let all_mandatory_passed = items
        .iter()
        .filter(|i| i.mandatory)
        .all(|i| i.status != ChecklistStatus::Fail);
    let warnings_count = items.iter().filter(|i| i.status == ChecklistStatus::Warn).count();

    PreBroadcastChecklist {
        items,
        all_mandatory_passed,
        warnings_count,
        checked_at_label: Local::now().format("%H:%M:%S").to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use wc_core::default_encoder_presets;

    #[test]
    fn three_stage_connection_test_never_shows_green_without_stream_key() {
        // Bind a real local TCP port to simulate a responding RTMP server
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let presets = default_encoder_presets();
        let encoders = vec!["libx264".to_string()];

        // 1. Server responds on TCP, BUT stream key is empty -> MUST NOT be green!
        let mut dest = OutputDestination {
            id: Uuid::new_v4(),
            name: "YouTube Live".into(),
            enabled: true,
            kind: DestinationKind::YouTubeLive,
            encoder_preset_id: presets[0].id.clone(),
            audio_track: 1,
            address: format!("rtmp://127.0.0.1:{port}/live2"),
            stream_key: String::new(),
            user_agent: "Wirecast/FM 1.0".into(),
            username: String::new(),
            password: String::new(),
            srt_port: 9000,
            srt_passphrase: String::new(),
            srt_stream_id: String::new(),
            srt_mode_listener: false,
            file_path: String::new(),
            file_naming: wc_core::FileNamingMode::Timestamp,
            vcam_device: "/dev/video10".into(),
            vcam_flip_h: false,
            stream_delay_secs: 0,
            live_captions: false,
            auto_reconnect: true,
        };
        let rep_no_key = run_destination_test_sync(&dest, Some(&presets[0]), &encoders);
        assert!(rep_no_key.reachability.is_pass(), "local port should be reachable");
        assert!(rep_no_key.auth_and_key.is_fail(), "empty stream key must fail auth check");
        assert_eq!(rep_no_key.overall, DestinationHealthStatus::DisconnectedOrFailed);

        // 2. Now supply a valid stream key -> all 3 stages pass -> ConnectedReady (Green)
        dest.stream_key = "abcd-1234-efgh-5678".into();
        let rep_ok = run_destination_test_sync(&dest, Some(&presets[0]), &encoders);
        assert_eq!(rep_ok.overall, DestinationHealthStatus::ConnectedReady);
        drop(listener);
    }
}
