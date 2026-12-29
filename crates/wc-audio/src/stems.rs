use crate::dsp::{SAMPLE_RATE, StereoSample};
use anyhow::{Context, Result};
use chrono::Local;
use crossbeam_channel::{Receiver, Sender, bounded};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread::{self, JoinHandle};
use wc_core::AudioStemFormat;

struct StemTrackWriter {
    tx: Sender<Vec<StereoSample>>,
    _handle: Option<JoinHandle<()>>,
}

/// Real-time-safe Multitrack Audio Stem & Bus Recorder.
/// Simultaneously writes isolated per-channel stems + Master + Bus stems to WAV (16/24-bit pure Rust)
/// or FLAC / MP3 / AAC (via FFmpeg) without ever blocking the real-time audio mixer callback!
pub struct MultitrackStemRecorder {
    output_dir: PathBuf,
    format: AudioStemFormat,
    tracks: HashMap<String, StemTrackWriter>,
}

impl MultitrackStemRecorder {
    pub fn start(base_folder: &str, format: AudioStemFormat) -> Result<Self> {
        let ts = Local::now().format("%Y%m%d_%H%M%S");
        let dir = PathBuf::from(base_folder).join(format!("stems_{ts}"));
        std::fs::create_dir_all(&dir)
            .with_context(|| format!("Failed to create stem folder {}", dir.display()))?;
        Ok(Self {
            output_dir: dir,
            format,
            tracks: HashMap::new(),
        })
    }

    pub fn output_dir(&self) -> &Path {
        &self.output_dir
    }

    pub fn track_count(&self) -> usize {
        self.tracks.len()
    }

    /// Push one stereo block for a named stem (e.g. "00_Master_Mix", "01_Mic_1", "Bus_Vocals").
    /// Uses non-blocking `try_send` so disk I/O NEVER stalls live broadcast audio.
    pub fn push_track_block(&mut self, track_name: &str, samples: &[StereoSample]) {
        let key = sanitize_filename(track_name);
        if !self.tracks.contains_key(&key) {
            let ext = self.format.extension();
            let path = self.output_dir.join(format!("{key}.{ext}"));
            let (tx, rx) = bounded::<Vec<StereoSample>>(128);
            let fmt = self.format;
            let handle = thread::Builder::new()
                .name(format!("wc-stem-{}", &key[..key.len().min(10)]))
                .spawn(move || {
                    let _ = run_stem_writer(path, fmt, rx);
                })
                .ok();
            self.tracks.insert(
                key.clone(),
                StemTrackWriter {
                    tx,
                    _handle: handle,
                },
            );
        }
        if let Some(writer) = self.tracks.get(&key) {
            let _ = writer.tx.try_send(samples.to_vec());
        }
    }

    /// Cleanly flush and finalize all open WAV headers / FFmpeg pipes and return the stem directory.
    pub fn stop(mut self) -> PathBuf {
        for (_, w) in self.tracks.drain() {
            drop(w.tx);
            if let Some(h) = w._handle {
                let _ = h.join();
            }
        }
        self.output_dir
    }
}

fn sanitize_filename(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if clean.is_empty() {
        "stem".into()
    } else {
        clean
    }
}

fn run_stem_writer(
    path: PathBuf,
    format: AudioStemFormat,
    rx: Receiver<Vec<StereoSample>>,
) -> Result<()> {
    match format {
        AudioStemFormat::Wav16 => write_wav_stream(&path, 16, rx),
        AudioStemFormat::Wav24 => write_wav_stream(&path, 24, rx),
        AudioStemFormat::Flac | AudioStemFormat::Mp3 | AudioStemFormat::Aac => {
            write_ffmpeg_audio_stream(&path, format, rx)
        }
    }
}

/// Pure-Rust streaming 16-bit / 24-bit PCM RIFF/WAVE writer (exact RIFF header patching on close)
fn write_wav_stream(
    path: &Path,
    bits_per_sample: u16,
    rx: Receiver<Vec<StereoSample>>,
) -> Result<()> {
    let file = File::create(path)?;
    let mut w = BufWriter::new(file);
    let channels: u16 = 2;
    let sample_rate: u32 = SAMPLE_RATE as u32;
    let bytes_per_sample = (bits_per_sample / 8) as u32;
    let byte_rate = sample_rate * (channels as u32) * bytes_per_sample;
    let block_align = channels * (bits_per_sample / 8);

    // 44-byte canonical RIFF/WAVE header (sizes patched on close)
    w.write_all(b"RIFF")?;
    w.write_all(&0u32.to_le_bytes())?;
    w.write_all(b"WAVE")?;
    w.write_all(b"fmt ")?;
    w.write_all(&16u32.to_le_bytes())?; // PCM fmt chunk size
    w.write_all(&1u16.to_le_bytes())?; // AudioFormat = 1 (PCM)
    w.write_all(&channels.to_le_bytes())?;
    w.write_all(&sample_rate.to_le_bytes())?;
    w.write_all(&byte_rate.to_le_bytes())?;
    w.write_all(&block_align.to_le_bytes())?;
    w.write_all(&bits_per_sample.to_le_bytes())?;
    w.write_all(b"data")?;
    w.write_all(&0u32.to_le_bytes())?;

    let mut data_bytes: u32 = 0;
    while let Ok(block) = rx.recv() {
        if bits_per_sample == 16 {
            for s in block {
                let l = (s.l.clamp(-1.0, 1.0) * 32767.0) as i16;
                let r = (s.r.clamp(-1.0, 1.0) * 32767.0) as i16;
                w.write_all(&l.to_le_bytes())?;
                w.write_all(&r.to_le_bytes())?;
                data_bytes = data_bytes.saturating_add(4);
            }
        } else {
            // 24-bit signed little-endian PCM
            for s in block {
                let l = (s.l.clamp(-1.0, 1.0) * 8_388_607.0) as i32;
                let r = (s.r.clamp(-1.0, 1.0) * 8_388_607.0) as i32;
                let lb = l.to_le_bytes();
                let rb = r.to_le_bytes();
                w.write_all(&lb[0..3])?;
                w.write_all(&rb[0..3])?;
                data_bytes = data_bytes.saturating_add(6);
            }
        }
    }

    w.flush()?;
    let mut file = w.into_inner()?;
    let riff_size = 36u32.saturating_add(data_bytes);
    file.seek(SeekFrom::Start(4))?;
    file.write_all(&riff_size.to_le_bytes())?;
    file.seek(SeekFrom::Start(40))?;
    file.write_all(&data_bytes.to_le_bytes())?;
    file.flush()?;
    Ok(())
}

fn write_ffmpeg_audio_stream(
    path: &Path,
    format: AudioStemFormat,
    rx: Receiver<Vec<StereoSample>>,
) -> Result<()> {
    let mut cmd = Command::new("ffmpeg");
    cmd.args([
        "-hide_banner",
        "-loglevel",
        "error",
        "-y",
        "-f",
        "f32le",
        "-ar",
        "48000",
        "-ac",
        "2",
        "-i",
        "pipe:0",
    ]);
    match format {
        AudioStemFormat::Flac => {
            cmd.args(["-c:a", "flac"]);
        }
        AudioStemFormat::Mp3 => {
            cmd.args(["-c:a", "libmp3lame", "-b:a", "320k"]);
        }
        AudioStemFormat::Aac => {
            cmd.args(["-c:a", "aac", "-b:a", "256k"]);
        }
        _ => {}
    }
    cmd.arg(path);
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    let mut child: Child = cmd.spawn()?;
    if let Some(mut stdin) = child.stdin.take() {
        while let Ok(block) = rx.recv() {
            let mut bytes = Vec::with_capacity(block.len() * 8);
            for s in block {
                bytes.extend_from_slice(&s.l.to_le_bytes());
                bytes.extend_from_slice(&s.r.to_le_bytes());
            }
            if stdin.write_all(&bytes).is_err() {
                break;
            }
        }
        let _ = stdin.flush();
    }
    let _ = child.wait();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    #[test]
    fn multitrack_wav_stem_recorder_writes_valid_audio_files() {
        let tmp_root = std::env::temp_dir().join(format!("wc_stems_test_{}", uuid::Uuid::new_v4()));
        let mut rec = MultitrackStemRecorder::start(
            &tmp_root.to_string_lossy(),
            AudioStemFormat::Wav24,
        )
        .unwrap();

        let block: Vec<StereoSample> = (0..960)
            .map(|i| {
                let v = (2.0 * PI * 440.0 * i as f32 / SAMPLE_RATE).sin() * 0.4;
                StereoSample { l: v, r: v }
            })
            .collect();

        for _ in 0..10 {
            rec.push_track_block("00_Master_Mix", &block);
            rec.push_track_block("01_Host_Mic", &block);
        }
        let dir = rec.stop();

        let master_wav = dir.join("00_Master_Mix.wav");
        let mic_wav = dir.join("01_Host_Mic.wav");
        assert!(master_wav.exists(), "master stem WAV must exist");
        assert!(mic_wav.exists(), "isolated mic stem WAV must exist");

        // 10 blocks * 960 frames * 6 bytes (24-bit stereo) + 44 header = 57,644 bytes
        assert_eq!(std::fs::metadata(&master_wav).unwrap().len(), 57_644);

        let probe = Command::new("ffprobe")
            .args([
                "-v",
                "error",
                "-show_entries",
                "stream=codec_name,sample_rate,channels",
                "-of",
                "csv=p=0",
            ])
            .arg(&master_wav)
            .output()
            .unwrap();
        let out = String::from_utf8_lossy(&probe.stdout);
        assert!(
            out.contains("pcm_s24le") && out.contains("48000") && out.contains("2"),
            "unexpected ffprobe stem output: {out}"
        );

        let _ = std::fs::remove_dir_all(&tmp_root);
    }
}
