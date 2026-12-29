use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use uuid::Uuid;
use wc_core::{MediaBinItem, MediaKind};

#[derive(Debug, Clone)]
pub struct ProbedMediaInfo {
    pub kind: MediaKind,
    pub duration_secs: f64,
    pub width: u32,
    pub height: u32,
    pub fps: f32,
    pub audio_channels: u32,
    pub video_codec: String,
    pub audio_codec: String,
}

/// Probe real media file metadata via `ffprobe` (never silently discards unsupported formats).
pub fn probe_media_file(path: &Path) -> Result<ProbedMediaInfo> {
    if !path.exists() {
        anyhow::bail!("Media file does not exist: {}", path.display());
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_lowercase())
        .unwrap_or_default();

    // Fast path for still images using `image` crate (instant dimensions, 5.0s default NLE clip duration)
    if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "bmp" | "gif") {
        let (w, h) = image::image_dimensions(path).unwrap_or((1920, 1080));
        return Ok(ProbedMediaInfo {
            kind: MediaKind::Image,
            duration_secs: 5.0,
            width: w,
            height: h,
            fps: 30.0,
            audio_channels: 0,
            video_codec: ext,
            audio_codec: String::new(),
        });
    }

    let out = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
        ])
        .arg(path)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .context("Failed to execute ffprobe")?;

    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        anyhow::bail!("Unsupported or unreadable media file ({}): {}", path.display(), err.trim());
    }

    let json: serde_json::Value =
        serde_json::from_slice(&out.stdout).context("Invalid ffprobe JSON output")?;

    let mut duration_secs = json
        .get("format")
        .and_then(|f| f.get("duration"))
        .and_then(|v| v.as_str())
        .and_then(|s| s.parse::<f64>().ok())
        .unwrap_or(0.0);

    let mut width = 0u32;
    let mut height = 0u32;
    let mut fps = 30.0_f32;
    let mut audio_channels = 0u32;
    let mut video_codec = String::new();
    let mut audio_codec = String::new();
    let mut has_video = false;
    let mut has_audio = false;

    if let Some(streams) = json.get("streams").and_then(|s| s.as_array()) {
        for s in streams {
            let ctype = s.get("codec_type").and_then(|v| v.as_str()).unwrap_or("");
            if ctype == "video" && !has_video {
                has_video = true;
                width = s.get("width").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                height = s.get("height").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                video_codec = s
                    .get("codec_name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                if let Some(rfr) = s.get("r_frame_rate").and_then(|v| v.as_str()) {
                    fps = parse_fraction(rfr).unwrap_or(30.0);
                }
                if duration_secs <= 0.0 {
                    duration_secs = s
                        .get("duration")
                        .and_then(|v| v.as_str())
                        .and_then(|d| d.parse::<f64>().ok())
                        .unwrap_or(0.0);
                }
            } else if ctype == "audio" && !has_audio {
                has_audio = true;
                audio_channels = s.get("channels").and_then(|v| v.as_u64()).unwrap_or(2) as u32;
                audio_codec = s
                    .get("codec_name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
            }
        }
    }

    if !has_video && !has_audio {
        anyhow::bail!("File contains no recognized audio or video streams: {}", path.display());
    }

    let kind = if has_video {
        MediaKind::Video
    } else {
        MediaKind::Audio
    };

    Ok(ProbedMediaInfo {
        kind,
        duration_secs: duration_secs.max(0.1),
        width,
        height,
        fps: fps.clamp(1.0, 240.0),
        audio_channels,
        video_codec,
        audio_codec,
    })
}

fn parse_fraction(s: &str) -> Option<f32> {
    if let Some((num, den)) = s.split_once('/') {
        let n = num.parse::<f32>().ok()?;
        let d = den.parse::<f32>().ok()?;
        if d > 0.0 { Some(n / d) } else { None }
    } else {
        s.parse::<f32>().ok()
    }
}

/// Extract normalized [0.0..1.0] real audio waveform peaks for timeline clip display (fast 4 kHz mono pass).
pub fn extract_waveform_peaks(path: &Path, num_bins: usize) -> Vec<f32> {
    let bins = num_bins.clamp(8, 256);
    let out = Command::new("ffmpeg")
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-i",
        ])
        .arg(path)
        .args(["-vn", "-ac", "1", "-ar", "4000", "-f", "f32le", "pipe:1"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output();

    let Ok(out) = out else {
        return Vec::new();
    };
    if !out.status.success() || out.stdout.len() < 8 {
        return Vec::new();
    }

    let samples: Vec<f32> = out
        .stdout
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]).abs())
        .collect();
    if samples.is_empty() {
        return Vec::new();
    }

    let chunk_size = (samples.len() / bins).max(1);
    let mut peaks = Vec::with_capacity(bins);
    for chunk in samples.chunks(chunk_size).take(bins) {
        let max_v = chunk.iter().copied().fold(0.0_f32, f32::max);
        peaks.push(max_v.clamp(0.0, 1.0));
    }
    peaks
}

/// Build a fully probed `MediaBinItem` (with real metadata & waveform peaks) ready for the NLE Media Bin.
pub fn build_media_bin_item(path: &Path, folder: &str, origin: &str) -> Result<MediaBinItem> {
    let info = probe_media_file(path)?;
    let peaks = if info.audio_channels > 0 {
        extract_waveform_peaks(path, 64)
    } else {
        Vec::new()
    };
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("Media Clip")
        .to_string();

    Ok(MediaBinItem {
        id: Uuid::new_v4(),
        name,
        folder: folder.to_string(),
        path: path.to_string_lossy().to_string(),
        kind: info.kind,
        duration_secs: info.duration_secs,
        width: info.width,
        height: info.height,
        fps: info.fps,
        audio_channels: info.audio_channels,
        proxy_path: None,
        missing: false,
        waveform_peaks: peaks,
        origin: origin.to_string(),
    })
}

/// Generate a fast-scrub 640x360 edit proxy MP4 for heavy 1080p/4K footage.
pub fn generate_proxy_media(src_path: &Path, proxy_dir: &Path) -> Result<PathBuf> {
    std::fs::create_dir_all(proxy_dir)?;
    let stem = src_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("clip");
    let out_path = proxy_dir.join(format!("{stem}_proxy.mp4"));
    let status = Command::new("ffmpeg")
        .args(["-hide_banner", "-loglevel", "error", "-y", "-i"])
        .arg(src_path)
        .args([
            "-vf",
            "scale=640:-2",
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-crf",
            "25",
            "-g",
            "15",
            "-c:a",
            "aac",
            "-b:a",
            "128k",
        ])
        .arg(&out_path)
        .status()
        .context("Failed to run ffmpeg proxy generator")?;

    if !status.success() || !out_path.exists() {
        anyhow::bail!("FFmpeg proxy generation failed for {}", src_path.display());
    }
    Ok(out_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_and_waveform_extract_real_media_metadata() {
        let tmp = std::env::temp_dir().join(format!("wc_probe_test_{}.mp4", Uuid::new_v4()));
        let ok = Command::new("ffmpeg")
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-f",
                "lavfi",
                "-i",
                "color=c=green:s=320x180:r=25:d=1.0",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:sample_rate=48000:duration=1.0",
                "-c:v",
                "libx264",
                "-c:a",
                "aac",
                "-shortest",
            ])
            .arg(&tmp)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        assert!(ok, "ffmpeg test clip generation failed");

        let item = build_media_bin_item(&tmp, "Imported", "Imported").expect("probe media");
        assert_eq!(item.kind, MediaKind::Video);
        assert_eq!(item.width, 320);
        assert_eq!(item.height, 180);
        assert!((item.fps - 25.0).abs() < 1.0);
        assert!(item.duration_secs >= 0.8);
        assert!(
            item.waveform_peaks.iter().any(|&p| p > 0.05),
            "expected non-zero waveform peaks"
        );

        let _ = std::fs::remove_file(&tmp);
    }
}
