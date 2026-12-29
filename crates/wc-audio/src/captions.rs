use crossbeam_channel::{Receiver, Sender, bounded};
use parking_lot::RwLock;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct WhisperRuntimeStatus {
    pub binary_path: Option<String>,
    pub model_path: Option<String>,
    pub ready: bool,
    pub detail: String,
}

#[derive(Debug, Clone)]
pub struct LiveCaptionCue {
    pub index: u32,
    pub start_secs: f64,
    pub end_secs: f64,
    pub text: String,
}

/// Detect installed local `whisper-cli` / `whisper-cpp` / `whisper` binary and GGML `.bin` model.
pub fn detect_whisper_runtime(custom_model_path: &str) -> WhisperRuntimeStatus {
    let bin_candidates = ["whisper-cli", "whisper-cpp", "whisper", "main"];
    let mut binary_path = None;
    for bin in bin_candidates {
        if let Ok(out) = Command::new("which").arg(bin).output() {
            if out.status.success() {
                let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !p.is_empty() {
                    binary_path = Some(p);
                    break;
                }
            }
        }
    }

    let mut model_path = None;
    if !custom_model_path.trim().is_empty() && Path::new(custom_model_path.trim()).is_file() {
        model_path = Some(custom_model_path.trim().to_string());
    } else {
        let mut search_dirs: Vec<PathBuf> = vec![
            PathBuf::from("/usr/share/whisper"),
            PathBuf::from("/usr/local/share/whisper"),
        ];
        if let Ok(home) = std::env::var("HOME") {
            search_dirs.push(PathBuf::from(&home).join(".local/share/whisper"));
            search_dirs.push(PathBuf::from(&home).join(".cache/whisper"));
        }
        'outer: for dir in search_dirs {
            if let Ok(entries) = std::fs::read_dir(&dir) {
                for e in entries.flatten() {
                    let p = e.path();
                    if p.extension().and_then(|s| s.to_str()) == Some("bin")
                        && p.file_name()
                            .and_then(|s| s.to_str())
                            .map(|n| n.starts_with("ggml-"))
                            .unwrap_or(false)
                    {
                        model_path = Some(p.to_string_lossy().to_string());
                        break 'outer;
                    }
                }
            }
        }
    }

    let ready = binary_path.is_some() && model_path.is_some();
    let detail = match (&binary_path, &model_path) {
        (Some(b), Some(m)) => format!("Ready ({b} + {})", Path::new(m).file_name().and_then(|s| s.to_str()).unwrap_or(m)),
        (None, Some(_)) => "whisper-cli not found in PATH (install whisper.cpp)".into(),
        (Some(_), None) => "No GGML Whisper model (.bin) found — select a ggml-base.en.bin model".into(),
        (None, None) => "Install whisper-cli (whisper.cpp) and a GGML .bin model for live AI captions".into(),
    };

    WhisperRuntimeStatus {
        binary_path,
        model_path,
        ready,
        detail,
    }
}

/// Real background Whisper speech-to-text worker:
/// buffers 16 kHz mono audio chunks off the real-time audio thread, runs `whisper-cli`,
/// publishes live closed-caption text for on-screen overlay rendering, and optionally writes `.srt`.
pub struct LiveCaptionsEngine {
    running: Arc<AtomicBool>,
    pcm_tx: Option<Sender<Vec<i16>>>,
    latest_caption: Arc<RwLock<String>>,
    history: Arc<RwLock<Vec<LiveCaptionCue>>>,
    status_line: Arc<RwLock<String>>,
    handle: Option<thread::JoinHandle<()>>,
}

impl Default for LiveCaptionsEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl LiveCaptionsEngine {
    pub fn new() -> Self {
        Self {
            running: Arc::new(AtomicBool::new(false)),
            pcm_tx: None,
            latest_caption: Arc::new(RwLock::new(String::new())),
            history: Arc::new(RwLock::new(Vec::new())),
            status_line: Arc::new(RwLock::new("Idle".into())),
            handle: None,
        }
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::Relaxed)
    }

    pub fn latest_caption(&self) -> String {
        self.latest_caption.read().clone()
    }

    pub fn status(&self) -> String {
        self.status_line.read().clone()
    }

    pub fn history(&self) -> Vec<LiveCaptionCue> {
        self.history.read().clone()
    }

    /// Non-blocking audio tap from Program mix (48 kHz interleaved stereo i16).
    pub fn push_stereo_48k(&self, stereo_i16: &[i16]) {
        if !self.is_running() {
            return;
        }
        if let Some(tx) = &self.pcm_tx {
            // Downsample 48 kHz stereo -> 16 kHz mono (every 3rd frame averaged L+R)
            let mut mono_16k = Vec::with_capacity(stereo_i16.len() / 6 + 1);
            let mut i = 0;
            while i + 1 < stereo_i16.len() {
                let l = stereo_i16[i] as i32;
                let r = stereo_i16[i + 1] as i32;
                mono_16k.push(((l + r) / 2) as i16);
                i += 6;
            }
            let _ = tx.try_send(mono_16k);
        }
    }

    pub fn start(
        &mut self,
        custom_model_path: &str,
        language: &str,
        srt_output_path: Option<PathBuf>,
    ) -> Result<(), String> {
        self.stop();
        let rt = detect_whisper_runtime(custom_model_path);
        if !rt.ready {
            *self.status_line.write() = rt.detail.clone();
            return Err(rt.detail);
        }
        let bin = rt.binary_path.unwrap();
        let model = rt.model_path.unwrap();
        let lang = if language.trim().is_empty() {
            "en".to_string()
        } else {
            language.trim().to_string()
        };

        let (tx, rx): (Sender<Vec<i16>>, Receiver<Vec<i16>>) = bounded(64);
        self.running.store(true, Ordering::Relaxed);
        *self.status_line.write() = format!("Listening ({lang})...");
        self.pcm_tx = Some(tx);

        let running = self.running.clone();
        let latest = self.latest_caption.clone();
        let history = self.history.clone();
        let status = self.status_line.clone();

        let h = thread::Builder::new()
            .name("wc-whisper-captions".into())
            .spawn(move || {
                let started = Instant::now();
                let mut accum: Vec<i16> = Vec::with_capacity(16_000 * 4);
                let mut cue_idx: u32 = 0;
                let tmp_wav = std::env::temp_dir().join("wirecast_rs_caption_chunk.wav");

                while running.load(Ordering::Relaxed) {
                    match rx.recv_timeout(Duration::from_millis(120)) {
                        Ok(chunk) => accum.extend_from_slice(&chunk),
                        Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
                        Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
                    }

                    // Process every ~3.0 seconds of 16 kHz mono audio (48,000 samples)
                    if accum.len() >= 48_000 {
                        let rms = compute_rms_i16(&accum);
                        let end_secs = started.elapsed().as_secs_f64();
                        let start_secs = (end_secs - 3.0).max(0.0);

                        if rms > 0.008 && write_wav_16k_mono(&tmp_wav, &accum).is_ok() {
                            if let Ok(out) = Command::new(&bin)
                                .args([
                                    "-m",
                                    &model,
                                    "-f",
                                    &tmp_wav.to_string_lossy(),
                                    "-l",
                                    &lang,
                                    "-nt",
                                    "--no-prints",
                                ])
                                .output()
                            {
                                if out.status.success() {
                                    let text = String::from_utf8_lossy(&out.stdout)
                                        .lines()
                                        .map(str::trim)
                                        .filter(|l| !l.is_empty() && !l.starts_with('['))
                                        .collect::<Vec<_>>()
                                        .join(" ");
                                    if !text.is_empty() {
                                        cue_idx += 1;
                                        *latest.write() = text.clone();
                                        let cue = LiveCaptionCue {
                                            index: cue_idx,
                                            start_secs,
                                            end_secs,
                                            text: text.clone(),
                                        };
                                        if let Some(srt_path) = &srt_output_path {
                                            let _ = append_srt_cue(srt_path, &cue);
                                        }
                                        let mut h = history.write();
                                        h.push(cue);
                                        if h.len() > 200 {
                                            h.remove(0);
                                        }
                                        *status.write() = format!("Live ({cue_idx} cues)");
                                    }
                                }
                            }
                        }
                        accum.clear();
                    }
                }
                let _ = std::fs::remove_file(&tmp_wav);
            })
            .map_err(|e| e.to_string())?;

        self.handle = Some(h);
        Ok(())
    }

    pub fn stop(&mut self) {
        self.running.store(false, Ordering::Relaxed);
        self.pcm_tx = None;
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
        *self.status_line.write() = "Idle".into();
    }
}

fn compute_rms_i16(samples: &[i16]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum: f64 = samples
        .iter()
        .map(|&s| {
            let v = s as f64 / 32768.0;
            v * v
        })
        .sum();
    (sum / samples.len() as f64).sqrt() as f32
}

pub fn write_wav_16k_mono(path: &Path, samples: &[i16]) -> std::io::Result<()> {
    let mut f = File::create(path)?;
    let data_bytes = (samples.len() * 2) as u32;
    let riff_size = 36 + data_bytes;
    f.write_all(b"RIFF")?;
    f.write_all(&riff_size.to_le_bytes())?;
    f.write_all(b"WAVEfmt ")?;
    f.write_all(&16u32.to_le_bytes())?;
    f.write_all(&1u16.to_le_bytes())?; // PCM
    f.write_all(&1u16.to_le_bytes())?; // mono
    f.write_all(&16_000u32.to_le_bytes())?; // sample rate
    f.write_all(&32_000u32.to_le_bytes())?; // byte rate
    f.write_all(&2u16.to_le_bytes())?; // block align
    f.write_all(&16u16.to_le_bytes())?; // bits per sample
    f.write_all(b"data")?;
    f.write_all(&data_bytes.to_le_bytes())?;
    for &s in samples {
        f.write_all(&s.to_le_bytes())?;
    }
    Ok(())
}

pub fn format_srt_timestamp(secs: f64) -> String {
    let ms_total = (secs.max(0.0) * 1000.0).round() as u64;
    let h = ms_total / 3_600_000;
    let m = (ms_total % 3_600_000) / 60_000;
    let s = (ms_total % 60_000) / 1_000;
    let ms = ms_total % 1_000;
    format!("{h:02}:{m:02}:{s:02},{ms:03}")
}

pub fn append_srt_cue(path: &Path, cue: &LiveCaptionCue) -> std::io::Result<()> {
    let mut f = OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(f, "{}", cue.index)?;
    writeln!(
        f,
        "{} --> {}",
        format_srt_timestamp(cue.start_secs),
        format_srt_timestamp(cue.end_secs)
    )?;
    writeln!(f, "{}\n", cue.text)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn srt_timestamp_and_wav_writer_are_valid() {
        assert_eq!(format_srt_timestamp(65.432), "00:01:05,432");
        let tmp = std::env::temp_dir().join("wc_test_caption_chunk.wav");
        let samples = vec![0i16; 1600];
        write_wav_16k_mono(&tmp, &samples).unwrap();
        let meta = std::fs::metadata(&tmp).unwrap();
        assert_eq!(meta.len(), 44 + 3200);
        let _ = std::fs::remove_file(&tmp);
    }
}
