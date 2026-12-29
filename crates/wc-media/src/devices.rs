use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone)]
pub struct CameraDeviceInfo {
    pub path: String,
    pub name: String,
    pub default_width: u32,
    pub default_height: u32,
    pub default_fps: u32,
}

#[derive(Debug, Clone)]
pub struct ScreenDisplayInfo {
    pub id: String,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone)]
pub struct AudioDeviceInfo {
    pub id: String,
    pub name: String,
    pub is_monitor: bool,
}

/// Cross-platform camera enumeration:
/// - Linux: V4L2 (/dev/video*)
/// - macOS: AVFoundation via ffmpeg -list_devices
/// - Windows: DirectShow via ffmpeg -list_devices
pub fn enumerate_cameras() -> Vec<CameraDeviceInfo> {
    #[cfg(target_os = "linux")]
    {
        let mut cams = Vec::new();
        let Ok(entries) = std::fs::read_dir("/dev") else {
            return cams;
        };
        let mut paths: Vec<String> = entries
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|n| n.starts_with("video"))
            .collect();
        paths.sort();

        for dev_name in paths {
            let dev_path = format!("/dev/{dev_name}");
            let sys_name_path = format!("/sys/class/video4linux/{dev_name}/name");
            let label = std::fs::read_to_string(&sys_name_path)
                .map(|s| s.trim().to_string())
                .unwrap_or_else(|_| dev_name.clone());

            let sys_index_path = format!("/sys/class/video4linux/{dev_name}/index");
            let index: u32 = std::fs::read_to_string(&sys_index_path)
                .ok()
                .and_then(|s| s.trim().parse().ok())
                .unwrap_or(0);
            if index != 0 {
                continue;
            }

            cams.push(CameraDeviceInfo {
                path: dev_path,
                name: format!("{label} ({dev_name})"),
                default_width: 1280,
                default_height: 720,
                default_fps: 30,
            });
        }
        cams
    }

    #[cfg(target_os = "macos")]
    {
        let mut cams = Vec::new();
        if let Ok(out) = Command::new("ffmpeg")
            .args(["-f", "avfoundation", "-list_devices", "true", "-i", ""])
            .output()
        {
            let stderr = String::from_utf8_lossy(&out.stderr);
            let mut in_video = false;
            for line in stderr.lines() {
                if line.contains("AVFoundation video devices:") {
                    in_video = true;
                    continue;
                }
                if line.contains("AVFoundation audio devices:") {
                    break;
                }
                if in_video {
                    if let Some(bracket) = line.rfind('[') {
                        if let Some(close) = line[bracket..].find(']') {
                            let idx = line[bracket + 1..bracket + close].trim();
                            let name = line[bracket + close + 1..].trim();
                            if !name.contains("Capture screen") && !idx.is_empty() {
                                cams.push(CameraDeviceInfo {
                                    path: idx.to_string(),
                                    name: name.to_string(),
                                    default_width: 1280,
                                    default_height: 720,
                                    default_fps: 30,
                                });
                            }
                        }
                    }
                }
            }
        }
        cams
    }

    #[cfg(target_os = "windows")]
    {
        let mut cams = Vec::new();
        if let Ok(out) = Command::new("ffmpeg")
            .args(["-list_devices", "true", "-f", "dshow", "-i", "dummy"])
            .output()
        {
            let stderr = String::from_utf8_lossy(&out.stderr);
            for line in stderr.lines() {
                if line.contains("(video)") {
                    if let Some(start) = line.find('"') {
                        if let Some(end) = line[start + 1..].find('"') {
                            let name = line[start + 1..start + 1 + end].to_string();
                            cams.push(CameraDeviceInfo {
                                path: format!("video={name}"),
                                name,
                                default_width: 1280,
                                default_height: 720,
                                default_fps: 30,
                            });
                        }
                    }
                }
            }
        }
        cams
    }
}

/// Cross-platform screen / display enumeration (Linux X11, macOS AVFoundation, Windows GDI)
pub fn enumerate_screens() -> Vec<ScreenDisplayInfo> {
    #[cfg(target_os = "linux")]
    {
        let display_env = std::env::var("DISPLAY").unwrap_or_else(|_| ":0.0".to_string());
        let mut screens = Vec::new();

        if let Ok(out) = Command::new("xrandr").arg("--query").output() {
            if out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout);
                for line in text.lines() {
                    if line.contains(" connected") {
                        let parts: Vec<&str> = line.split_whitespace().collect();
                        let name = parts.first().copied().unwrap_or("Display").to_string();
                        for tok in &parts {
                            if let Some((wh, xy)) = tok.split_once('+') {
                                if let (Some((w_s, h_s)), Some((x_s, y_s))) =
                                    (wh.split_once('x'), xy.split_once('+'))
                                {
                                    if let (Ok(w), Ok(h), Ok(x), Ok(y)) = (
                                        w_s.parse::<u32>(),
                                        h_s.parse::<u32>(),
                                        x_s.parse::<i32>(),
                                        y_s.parse::<i32>(),
                                    ) {
                                        screens.push(ScreenDisplayInfo {
                                            id: display_env.clone(),
                                            name: format!("Display {name} ({w}x{h})"),
                                            x,
                                            y,
                                            width: w,
                                            height: h,
                                        });
                                        break;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            screens.insert(
                0,
                ScreenDisplayInfo {
                    id: "pipewire://wayland".to_string(),
                    name: "Wayland PipeWire Screen Capture (Native Wayland)".to_string(),
                    x: 0,
                    y: 0,
                    width: 1920,
                    height: 1080,
                },
            );
        }

        if screens.is_empty() {
            screens.push(ScreenDisplayInfo {
                id: display_env,
                name: "Primary Desktop (1280x720)".to_string(),
                x: 0,
                y: 0,
                width: 1280,
                height: 720,
            });
        }
        screens
    }

    #[cfg(target_os = "macos")]
    {
        vec![ScreenDisplayInfo {
            id: "Capture screen 0".to_string(),
            name: "Main macOS Display (AVFoundation)".to_string(),
            x: 0,
            y: 0,
            width: 1280,
            height: 720,
        }]
    }

    #[cfg(target_os = "windows")]
    {
        vec![ScreenDisplayInfo {
            id: "desktop".to_string(),
            name: "Primary Windows Desktop (GDI Grab)".to_string(),
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        }]
    }
}

/// Cross-platform audio input device enumeration (Linux PulseAudio/PipeWire, macOS AVFoundation, Windows DirectShow)
pub fn enumerate_audio_inputs() -> Vec<AudioDeviceInfo> {
    #[cfg(target_os = "linux")]
    {
        let mut inputs = Vec::new();
        if let Ok(out) = Command::new("pactl")
            .args(["list", "short", "sources"])
            .output()
        {
            if out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout);
                for line in text.lines() {
                    let cols: Vec<&str> = line.split('\t').collect();
                    if cols.len() >= 2 {
                        let id = cols[1].trim().to_string();
                        let is_monitor = id.contains(".monitor");
                        let pretty = if is_monitor {
                            format!("System Audio ({})", short_pa_name(&id))
                        } else {
                            format!("Microphone ({})", short_pa_name(&id))
                        };
                        inputs.push(AudioDeviceInfo {
                            id,
                            name: pretty,
                            is_monitor,
                        });
                    }
                }
            }
        }
        if inputs.is_empty() {
            inputs.push(AudioDeviceInfo {
                id: "@DEFAULT_SOURCE@".to_string(),
                name: "Default Microphone".to_string(),
                is_monitor: false,
            });
        }
        inputs
    }

    #[cfg(target_os = "macos")]
    {
        let mut inputs = Vec::new();
        if let Ok(out) = Command::new("ffmpeg")
            .args(["-f", "avfoundation", "-list_devices", "true", "-i", ""])
            .output()
        {
            let stderr = String::from_utf8_lossy(&out.stderr);
            let mut in_audio = false;
            for line in stderr.lines() {
                if line.contains("AVFoundation audio devices:") {
                    in_audio = true;
                    continue;
                }
                if in_audio {
                    if let Some(bracket) = line.rfind('[') {
                        if let Some(close) = line[bracket..].find(']') {
                            let idx = line[bracket + 1..bracket + close].trim();
                            let name = line[bracket + close + 1..].trim();
                            if !idx.is_empty() {
                                inputs.push(AudioDeviceInfo {
                                    id: format!(":{idx}"),
                                    name: name.to_string(),
                                    is_monitor: false,
                                });
                            }
                        }
                    }
                }
            }
        }
        if inputs.is_empty() {
            inputs.push(AudioDeviceInfo {
                id: ":0".to_string(),
                name: "Default macOS Microphone".to_string(),
                is_monitor: false,
            });
        }
        inputs
    }

    #[cfg(target_os = "windows")]
    {
        let mut inputs = Vec::new();
        if let Ok(out) = Command::new("ffmpeg")
            .args(["-list_devices", "true", "-f", "dshow", "-i", "dummy"])
            .output()
        {
            let stderr = String::from_utf8_lossy(&out.stderr);
            for line in stderr.lines() {
                if line.contains("(audio)") {
                    if let Some(start) = line.find('"') {
                        if let Some(end) = line[start + 1..].find('"') {
                            let name = line[start + 1..start + 1 + end].to_string();
                            inputs.push(AudioDeviceInfo {
                                id: format!("audio={name}"),
                                name,
                                is_monitor: false,
                            });
                        }
                    }
                }
            }
        }
        if inputs.is_empty() {
            inputs.push(AudioDeviceInfo {
                id: "audio=default".to_string(),
                name: "Default Windows Microphone".to_string(),
                is_monitor: false,
            });
        }
        inputs
    }
}

/// Cross-platform audio output playback sink enumeration
#[allow(unused_mut)]
pub fn enumerate_audio_outputs() -> Vec<AudioDeviceInfo> {
    let mut outputs = vec![AudioDeviceInfo {
        id: "@DEFAULT_SINK@".to_string(),
        name: "Default Output".to_string(),
        is_monitor: false,
    }];
    #[cfg(target_os = "linux")]
    if let Ok(out) = Command::new("pactl")
        .args(["list", "short", "sinks"])
        .output()
    {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            for line in text.lines() {
                let cols: Vec<&str> = line.split('\t').collect();
                if cols.len() >= 2 {
                    let id = cols[1].trim().to_string();
                    outputs.push(AudioDeviceInfo {
                        name: short_pa_name(&id),
                        id,
                        is_monitor: false,
                    });
                }
            }
        }
    }
    outputs
}

#[cfg(target_os = "linux")]
fn short_pa_name(id: &str) -> String {
    let trimmed = id
        .trim_start_matches("alsa_input.")
        .trim_start_matches("alsa_output.");
    if trimmed.len() > 42 {
        format!("{}...", &trimmed[..39])
    } else {
        trimmed.to_string()
    }
}

/// Probe media duration using ffprobe (cross-platform)
pub fn probe_media_duration(path: &Path) -> Option<f64> {
    let out = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
        ])
        .arg(path)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse::<f64>()
        .ok()
}
