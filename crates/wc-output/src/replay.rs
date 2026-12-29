use anyhow::{Context, Result};
use chrono::Local;
use parking_lot::Mutex;
use std::collections::VecDeque;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::Instant;

struct BufferedFrame {
    captured_at: Instant,
    rgba: Arc<Vec<u8>>,
}

/// Real Instant Replay & ISO Rolling Ring-Buffer Engine
/// Continuously buffers Program frames in memory and slices real playable MP4 replay clips on demand!
pub struct ReplayBufferEngine {
    active: bool,
    started_at: Option<Instant>,
    mark_in_at: Option<Instant>,
    width: u32,
    height: u32,
    fps: u32,
    max_frames: usize,
    ring: Mutex<VecDeque<BufferedFrame>>,
}

impl Default for ReplayBufferEngine {
    fn default() -> Self {
        Self::new(640, 360, 15, 20)
    }
}

impl ReplayBufferEngine {
    pub fn new(width: u32, height: u32, fps: u32, max_seconds: u32) -> Self {
        let max_frames = (fps as usize * max_seconds.clamp(5, 60) as usize).min(600);
        Self {
            active: false,
            started_at: None,
            mark_in_at: None,
            width,
            height,
            fps,
            max_frames,
            ring: Mutex::new(VecDeque::new()),
        }
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn start(&mut self, width: u32, height: u32, fps: u32, max_seconds: u32) {
        self.width = width;
        self.height = height;
        self.fps = fps.clamp(10, 30);
        self.max_frames = (self.fps as usize * max_seconds.clamp(5, 30) as usize).min(450);
        self.ring.lock().clear();
        self.active = true;
        self.started_at = Some(Instant::now());
        self.mark_in_at = None;
    }

    pub fn stop(&mut self) {
        self.active = false;
        self.started_at = None;
        self.mark_in_at = None;
        let mut ring = self.ring.lock();
        ring.clear();
        ring.shrink_to_fit();
    }

    pub fn elapsed_secs(&self) -> f64 {
        self.started_at
            .map(|t| t.elapsed().as_secs_f64())
            .unwrap_or(0.0)
    }

    pub fn mark_in(&mut self) {
        if self.active {
            self.mark_in_at = Some(Instant::now());
        }
    }

    pub fn clear_mark_in(&mut self) {
        self.mark_in_at = None;
    }

    pub fn mark_in_elapsed_secs(&self) -> f64 {
        self.mark_in_at
            .map(|t| t.elapsed().as_secs_f64())
            .unwrap_or(0.0)
    }

    pub fn has_mark_in(&self) -> bool {
        self.mark_in_at.is_some()
    }

    pub fn push_frame(&self, rgba: Arc<Vec<u8>>) {
        if !self.active {
            return;
        }
        let mut ring = self.ring.lock();
        if ring.len() >= self.max_frames {
            ring.pop_front();
        }
        ring.push_back(BufferedFrame {
            captured_at: Instant::now(),
            rgba,
        });
    }

    /// Export buffered replay frames [mark_in .. now] or [now - default_secs .. now] to a real playable MP4 file
    pub fn create_replay_clip(&self, folder: &str, default_duration_secs: u32) -> Result<PathBuf> {
        let frames: Vec<Arc<Vec<u8>>> = {
            let ring = self.ring.lock();
            if ring.is_empty() {
                anyhow::bail!("Replay buffer is empty. Start ISO/Replay recording first.");
            }
            if let Some(mark) = self.mark_in_at {
                ring.iter()
                    .filter(|f| f.captured_at >= mark)
                    .map(|f| f.rgba.clone())
                    .collect()
            } else {
                let want = (self.fps as usize * default_duration_secs.max(2) as usize)
                    .min(ring.len());
                ring.iter()
                    .skip(ring.len().saturating_sub(want))
                    .map(|f| f.rgba.clone())
                    .collect()
            }
        };

        if frames.is_empty() {
            anyhow::bail!("No frames captured since Mark-In.");
        }

        let dir = PathBuf::from(folder);
        std::fs::create_dir_all(&dir)?;
        let ts = Local::now().format("%Y%m%d_%H%M%S");
        let out_path = dir.join(format!("replay_{ts}.mp4"));

        let mut child = Command::new("ffmpeg")
            .args([
                "-y",
                "-hide_banner",
                "-loglevel",
                "error",
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgba",
                "-s",
                &format!("{}x{}", self.width, self.height),
                "-r",
                &self.fps.to_string(),
                "-i",
                "pipe:0",
                "-c:v",
                "libx264",
                "-preset",
                "ultrafast",
                "-pix_fmt",
                "yuv420p",
                "-movflags",
                "+faststart",
            ])
            .arg(&out_path)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .context("Failed to spawn ffmpeg for Instant Replay export")?;

        if let Some(mut stdin) = child.stdin.take() {
            for f in &frames {
                let _ = stdin.write_all(f);
            }
        }
        let status = child.wait()?;
        if !status.success() {
            anyhow::bail!("FFmpeg failed exporting Instant Replay clip");
        }
        Ok(out_path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instant_replay_exports_real_mp4_clip() {
        let mut replay = ReplayBufferEngine::new(160, 90, 15, 10);
        replay.start(160, 90, 15, 10);
        replay.mark_in();
        let frame = Arc::new(vec![180u8; 160 * 90 * 4]);
        for _ in 0..10 {
            replay.push_frame(frame.clone());
        }
        let dir = std::env::temp_dir().join("wirecast_rs_replay_test");
        let clip = replay
            .create_replay_clip(&dir.to_string_lossy(), 5)
            .unwrap();
        assert!(clip.exists());
        assert!(std::fs::metadata(&clip).unwrap().len() > 1000);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
