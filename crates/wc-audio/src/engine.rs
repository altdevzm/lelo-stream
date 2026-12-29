use crate::dsp::{
    ChannelMeter, DspChain, EbuR128Meter, LoudnessTelemetry, SAMPLE_RATE, StereoSample,
    db_to_linear, linear_to_db,
};
use crate::stems::MultitrackStemRecorder;
use anyhow::Result;
use crossbeam_channel::{Receiver, Sender, bounded};
use parking_lot::{Mutex, RwLock};
use std::collections::{HashMap, VecDeque};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use uuid::Uuid;
use wc_core::{
    AudioChannelSelection, AudioDuckingConfig, AudioLayerProperties, AudioStemFormat,
    MasterAudioState,
};

/// 20ms block at 48 kHz stereo = 960 stereo frames
pub const BLOCK_FRAMES: usize = 960;

#[derive(Debug, Clone, PartialEq)]
pub enum AudioSourceSpec {
    Device(String),
    MediaFile {
        path: String,
        playing: bool,
        position_secs: f64,
        speed: f32,
    },
    NetworkStream {
        url: String,
    },
    TestTone {
        freq_hz: f32,
        level_dbfs: f32,
    },
}

impl AudioSourceSpec {
    fn source_key(&self) -> String {
        match self {
            Self::Device(id) => format!("dev:{id}"),
            Self::MediaFile { path, .. } => format!("file:{path}"),
            Self::NetworkStream { url } => format!("net:{url}"),
            Self::TestTone { freq_hz, level_dbfs } => {
                format!("tone:{:.1}:{:.1}", freq_hz, level_dbfs)
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct ChannelMixRequest {
    pub layer_id: Uuid,
    pub channel_name: String,
    pub source: AudioSourceSpec,
    pub is_live: bool,
    pub is_preview: bool,
    pub props: AudioLayerProperties,
}

#[derive(Debug, Clone, Default)]
pub struct AudioMetersSnapshot {
    pub channels: HashMap<Uuid, ChannelMeter>,
    pub subgroup_meters: Vec<ChannelMeter>,
    pub aux_meters: Vec<ChannelMeter>,
    pub preview_meter: ChannelMeter,
    pub master_meter: ChannelMeter,
    pub loudness: LoudnessTelemetry,
    pub feedback_triggered: bool,
}

struct CaptureWorker {
    source_key: String,
    stop: Arc<AtomicBool>,
    playing: Arc<AtomicBool>,
    speed_x100: Arc<AtomicU64>,
    decoded_pos_ms: Arc<AtomicU64>,
    seek_request_ms: Arc<RwLock<Option<u64>>>,
    queue: Arc<RwLock<VecDeque<StereoSample>>>,
    _handle: Option<JoinHandle<()>>,
}

/// Real-time audio capture, media/network FFmpeg audio decoding, DSP mixer, bus router & monitor output engine
pub struct AudioEngine {
    stop: Arc<AtomicBool>,
    reset_loudness_flag: Arc<AtomicBool>,
    mix_requests: Arc<RwLock<Vec<ChannelMixRequest>>>,
    master_state: Arc<RwLock<MasterAudioState>>,
    ducking_state: Arc<RwLock<AudioDuckingConfig>>,
    meters: Arc<RwLock<AudioMetersSnapshot>>,
    pcm_subscribers: Arc<RwLock<Vec<Sender<Vec<i16>>>>>,
    stem_recorder: Arc<Mutex<Option<MultitrackStemRecorder>>>,
    _mixer_handle: Option<JoinHandle<()>>,
}

impl Default for AudioEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl AudioEngine {
    pub fn new() -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let mix_requests = Arc::new(RwLock::new(Vec::<ChannelMixRequest>::new()));
        let master_state = Arc::new(RwLock::new(MasterAudioState::default()));
        let ducking_state = Arc::new(RwLock::new(AudioDuckingConfig::default()));
        let meters = Arc::new(RwLock::new(AudioMetersSnapshot::default()));
        let pcm_subscribers = Arc::new(RwLock::new(Vec::<Sender<Vec<i16>>>::new()));
        let reset_loudness_flag = Arc::new(AtomicBool::new(false));
        let stem_recorder = Arc::new(Mutex::new(None::<MultitrackStemRecorder>));

        let stop_t = stop.clone();
        let reset_t = reset_loudness_flag.clone();
        let reqs_t = mix_requests.clone();
        let master_t = master_state.clone();
        let duck_t = ducking_state.clone();
        let meters_t = meters.clone();
        let subs_t = pcm_subscribers.clone();
        let stems_t = stem_recorder.clone();

        let handle = thread::Builder::new()
            .name("wc-audio-mixer".into())
            .spawn(move || {
                mixer_loop(
                    stop_t, reset_t, reqs_t, master_t, duck_t, meters_t, subs_t, stems_t,
                );
            })
            .ok();

        Self {
            stop,
            reset_loudness_flag,
            mix_requests,
            master_state,
            ducking_state,
            meters,
            pcm_subscribers,
            stem_recorder,
            _mixer_handle: handle,
        }
    }

    pub fn reset_loudness(&self) {
        self.reset_loudness_flag.store(true, Ordering::Relaxed);
    }

    pub fn start_stem_recording(&self, folder: &str, format: AudioStemFormat) -> Result<PathBuf> {
        let mut guard = self.stem_recorder.lock();
        if let Some(old) = guard.take() {
            old.stop();
        }
        let rec = MultitrackStemRecorder::start(folder, format)?;
        let dir = rec.output_dir().to_path_buf();
        *guard = Some(rec);
        Ok(dir)
    }

    pub fn stop_stem_recording(&self) -> Option<PathBuf> {
        self.stem_recorder.lock().take().map(|r| r.stop())
    }

    pub fn is_stem_recording(&self) -> bool {
        self.stem_recorder.lock().is_some()
    }

    pub fn stem_track_count(&self) -> usize {
        self.stem_recorder
            .lock()
            .as_ref()
            .map(|r| r.track_count())
            .unwrap_or(0)
    }

    pub fn update_routing(&self, requests: Vec<ChannelMixRequest>, master: MasterAudioState) {
        *self.mix_requests.write() = requests;
        *self.master_state.write() = master;
    }

    pub fn update_ducking(&self, cfg: AudioDuckingConfig) {
        *self.ducking_state.write() = cfg;
    }

    pub fn meters_snapshot(&self) -> AudioMetersSnapshot {
        self.meters.read().clone()
    }

    /// Subscribe to mixed 48kHz stereo S16LE PCM blocks for recording/streaming encoders
    pub fn subscribe_master_pcm(&self) -> Receiver<Vec<i16>> {
        let (tx, rx) = bounded(64);
        self.pcm_subscribers.write().push(tx);
        rx
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = self.stop_stem_recording();
    }
}

#[allow(clippy::too_many_arguments)]
fn mixer_loop(
    stop: Arc<AtomicBool>,
    reset_loudness_flag: Arc<AtomicBool>,
    mix_requests: Arc<RwLock<Vec<ChannelMixRequest>>>,
    master_state: Arc<RwLock<MasterAudioState>>,
    ducking_state: Arc<RwLock<AudioDuckingConfig>>,
    meters: Arc<RwLock<AudioMetersSnapshot>>,
    pcm_subscribers: Arc<RwLock<Vec<Sender<Vec<i16>>>>>,
    stem_recorder: Arc<Mutex<Option<MultitrackStemRecorder>>>,
) {
    let mut workers: HashMap<Uuid, CaptureWorker> = HashMap::new();
    let mut last_resync_at: HashMap<Uuid, Instant> = HashMap::new();
    let mut prev_target_ms: HashMap<Uuid, u64> = HashMap::new();
    let mut dsp_chains: HashMap<Uuid, DspChain> = HashMap::new();
    let mut master_dsp = DspChain::new();
    let mut ebu_meter = EbuR128Meter::new();
    let mut channel_clip_counts: HashMap<Uuid, u32> = HashMap::new();
    let mut monitor_sink: Option<Child> = None;
    let mut monitor_sink_device = String::new();
    let mut last_sink_attempt = Instant::now() - Duration::from_secs(5);
    let mut feedback_frames = 0u32;
    let mut duck_gain_env: f32 = 1.0;
    let mut next_tick = Instant::now();
    let mut prev_tail_sample: HashMap<Uuid, StereoSample> = HashMap::new();
    let mut worker_primed: HashMap<Uuid, bool> = HashMap::new();

    while !stop.load(Ordering::Relaxed) {
        let tick_start = Instant::now();
        if reset_loudness_flag.swap(false, Ordering::Relaxed) {
            ebu_meter.reset();
            channel_clip_counts.clear();
        }
        let reqs = mix_requests.read().clone();
        let master = master_state.read().clone();
        let duck_cfg = ducking_state.read().clone();

        // Sync capture & decoder workers with active audio layers
        let active_ids: std::collections::HashSet<Uuid> =
            reqs.iter().map(|r| r.layer_id).collect();
        workers.retain(|id, w| {
            if !active_ids.contains(id) {
                w.stop.store(true, Ordering::Relaxed);
                last_resync_at.remove(id);
                prev_target_ms.remove(id);
                prev_tail_sample.remove(id);
                worker_primed.remove(id);
                false
            } else {
                true
            }
        });
        for req in &reqs {
            let key = req.source.source_key();
            let needs_spawn = match workers.get(&req.layer_id) {
                Some(w) => w.source_key != key,
                None => true,
            };
            if needs_spawn {
                if let Some(old) = workers.remove(&req.layer_id) {
                    old.stop.store(true, Ordering::Relaxed);
                }
                worker_primed.remove(&req.layer_id);
                prev_tail_sample.remove(&req.layer_id);
                workers.insert(req.layer_id, spawn_audio_worker(req.source.clone()));
            } else if let Some(w) = workers.get(&req.layer_id) {
                // Keep media file playback state (Play/Pause, Speed, Seek) tightly synchronized with wc-media
                if let AudioSourceSpec::MediaFile {
                    playing,
                    position_secs,
                    speed,
                    ..
                } = &req.source
                {
                    let was_playing = w.playing.swap(*playing, Ordering::Relaxed);
                    if !*playing && was_playing {
                        w.queue.write().clear();
                    }
                    let spd_x100 = (speed.clamp(0.25, 4.0) * 100.0).round() as u64;
                    w.speed_x100.store(spd_x100, Ordering::Relaxed);

                    let target_ms = (position_secs.max(0.0) * 1000.0) as u64;
                    let decoded_ms = w.decoded_pos_ms.load(Ordering::Relaxed);
                    let prev_t = prev_target_ms.insert(req.layer_id, target_ms);
                    // Detect an explicit user seek/scrub (position jumped > 600ms between ticks)
                    let user_scrubbed = prev_t
                        .map(|p| target_ms.abs_diff(p) > 600)
                        .unwrap_or(false);
                    // Avoid thrash-restarting FFmpeg audio mid-playback on minor decode/transition jitter:
                    // - User scrub: seek immediately
                    // - Passive drift: only resync if drift > 1200ms with a 3s cooldown
                    let cooldown_ok = last_resync_at
                        .get(&req.layer_id)
                        .map(|t| t.elapsed() >= Duration::from_secs(3))
                        .unwrap_or(true);
                    let drift_ms = target_ms.abs_diff(decoded_ms);
                    if *playing && (user_scrubbed || (drift_ms > 1200 && cooldown_ok)) {
                        *w.seek_request_ms.write() = Some(target_ms);
                        last_resync_at.insert(req.layer_id, Instant::now());
                    }
                }
            }
        }

        let any_solo = reqs.iter().any(|r| r.props.solo);
        let any_pfl = reqs.iter().any(|r| r.props.solo && r.props.pfl_solo);
        let m_gain = if master.master_muted {
            0.0
        } else {
            master.master_volume
        };
        let p_gain = master.preview_volume;

        let mut master_mix = vec![StereoSample::default(); BLOCK_FRAMES];
        let mut preview_mix = vec![StereoSample::default(); BLOCK_FRAMES];
        let mut monitor_mix = vec![StereoSample::default(); BLOCK_FRAMES];
        let mut channel_meters: HashMap<Uuid, ChannelMeter> = HashMap::new();
        let mut subgroup_mixes: Vec<Vec<StereoSample>> = master
            .subgroups
            .iter()
            .map(|_| vec![StereoSample::default(); BLOCK_FRAMES])
            .collect();
        let mut aux_mixes: Vec<Vec<StereoSample>> = master
            .aux_buses
            .iter()
            .map(|_| vec![StereoSample::default(); BLOCK_FRAMES])
            .collect();
        let mut stem_blocks: Vec<(String, Vec<StereoSample>)> = Vec::new();
        let stems_active = stem_recorder.lock().is_some();

        // Pre-pass: detect speech activity on ducking trigger channels (microphones / voice layers)
        let mut speech_trigger_peak = 0.0_f32;
        if duck_cfg.enabled {
            for req in &reqs {
                let is_trigger = req.props.ducking_trigger || matches!(req.source, AudioSourceSpec::Device(_));
                if is_trigger && !req.props.muted {
                    if let Some(w) = workers.get(&req.layer_id) {
                        let q = w.queue.read();
                        for s in q.iter().take(BLOCK_FRAMES) {
                            speech_trigger_peak = speech_trigger_peak.max(s.l.abs()).max(s.r.abs());
                        }
                    }
                }
            }
            let speech_db = linear_to_db(speech_trigger_peak);
            let target_duck = if speech_db > duck_cfg.threshold_db {
                10.0_f32.powf(-duck_cfg.reduction_db.clamp(0.0, 36.0) / 20.0)
            } else {
                1.0
            };
            let coeff = if target_duck < duck_gain_env {
                (20.0 / duck_cfg.attack_ms.max(10.0)).clamp(0.05, 1.0)
            } else {
                (20.0 / duck_cfg.release_ms.max(40.0)).clamp(0.02, 1.0)
            };
            duck_gain_env += (target_duck - duck_gain_env) * coeff;
        } else {
            duck_gain_env = 1.0;
        }

        for req in &reqs {
            let mut block = vec![StereoSample::default(); BLOCK_FRAMES];
            let media_paused = matches!(
                req.source,
                AudioSourceSpec::MediaFile { playing: false, .. }
            );
            if !media_paused {
                if let Some(w) = workers.get(&req.layer_id) {
                    let mut q = w.queue.write();
                    // Wait for a 60ms jitter pre-buffer before pulling the very first samples
                    // (prevents immediate crackling/underruns on Bluetooth & startup!)
                    let is_primed = worker_primed.get(&req.layer_id).copied().unwrap_or(false);
                    if !is_primed && q.len() >= BLOCK_FRAMES * 3 {
                        worker_primed.insert(req.layer_id, true);
                    }
                    if worker_primed.get(&req.layer_id).copied().unwrap_or(false) {
                        let mut last = prev_tail_sample
                            .get(&req.layer_id)
                            .copied()
                            .unwrap_or_default();
                        let mut filled = 0usize;
                        for slot in &mut block {
                            if let Some(s) = q.pop_front() {
                                let clean = StereoSample {
                                    l: if s.l.is_finite() { s.l } else { 0.0 },
                                    r: if s.r.is_finite() { s.r } else { 0.0 },
                                };
                                *slot = clean;
                                last = clean;
                                filled += 1;
                            } else {
                                break;
                            }
                        }
                        // If worker ran short mid-block, smoothly taper to zero instead of hard-stepping
                        // (hard steps create high-frequency 'sss' static / clicks!)
                        if filled < BLOCK_FRAMES {
                            let rem = (BLOCK_FRAMES - filled).min(64);
                            for k in 0..rem {
                                let fade = 1.0 - (k + 1) as f32 / (rem as f32 + 1.0);
                                block[filled + k] = StereoSample {
                                    l: last.l * fade,
                                    r: last.r * fade,
                                };
                            }
                            last = StereoSample::default();
                            // If completely drained, re-prime 60ms so Bluetooth doesn't stutter repeatedly
                            if filled == 0 {
                                worker_primed.insert(req.layer_id, false);
                            }
                        }
                        prev_tail_sample.insert(req.layer_id, last);
                    }
                }
            }

            // Channel selection (Left / Right / Stereo)
            match req.props.channel_selection {
                AudioChannelSelection::LeftOnly => {
                    for s in &mut block {
                        s.r = s.l;
                    }
                }
                AudioChannelSelection::RightOnly => {
                    for s in &mut block {
                        s.l = s.r;
                    }
                }
                AudioChannelSelection::Inherit | AudioChannelSelection::Stereo => {}
            }

            // Full Pro DAW channel strip: Input Gain, Phase, HPF/LPF, 6-band EQ, Gate, Compressor (GR), De-Esser, Limiter, Delay, FX rack
            let chain = dsp_chains.entry(req.layer_id).or_default();
            let gr_db = chain.process_channel_strip(&mut block, &req.props);

            // Apply gain, sidechain audio ducking & constant-power pan
            let muted = req.props.muted || (any_solo && !req.props.solo);
            let duck_mult = if duck_cfg.enabled
                && (req.props.duck_on_speech || matches!(req.source, AudioSourceSpec::MediaFile { .. }))
                && !req.props.ducking_trigger
            {
                duck_gain_env
            } else {
                1.0
            };
            let gain = if muted { 0.0 } else { req.props.volume * duck_mult };
            let pan_angle = (req.props.pan.clamp(-1.0, 1.0) + 1.0) * 0.25 * std::f32::consts::PI;
            let pan_l = pan_angle.cos() * std::f32::consts::SQRT_2;
            let pan_r = pan_angle.sin() * std::f32::consts::SQRT_2;

            // Route each channel ONCE to local monitor bus (PFL solo overrides with pre-fader audition)
            let is_pfl_channel = req.props.solo && req.props.pfl_solo;
            let mon_gain = if any_pfl {
                if is_pfl_channel { 1.0 } else { 0.0 }
            } else if req.is_live && master.master_monitor_on && !master.master_muted {
                m_gain
            } else if req.is_preview && master.preview_monitor_on {
                p_gain
            } else if req.props.monitor {
                1.0
            } else {
                0.0
            };

            // Pre-fader aux sends (tapped before channel fader)
            if !req.props.muted {
                for send in &req.props.aux_sends {
                    if send.enabled && send.pre_fader {
                        if let Some(aux_buf) = aux_mixes.get_mut(send.aux_index) {
                            let sg = db_to_linear(send.level_db.clamp(-60.0, 6.0));
                            for (i, s) in block.iter().enumerate() {
                                aux_buf[i].l += s.l * sg;
                                aux_buf[i].r += s.r * sg;
                            }
                        }
                    }
                }
            }
            let assigned_sub = req
                .props
                .subgroup_index
                .filter(|&idx| idx < subgroup_mixes.len());

            let mut peak_l = 0.0_f32;
            let mut peak_r = 0.0_f32;
            let mut rms_acc = 0.0_f64;
            let mut block_clipped = false;
            for (i, s) in block.iter_mut().enumerate() {
                let (pre_l, pre_r) = (s.l, s.r);
                s.l *= gain * pan_l;
                s.r *= gain * pan_r;
                peak_l = peak_l.max(s.l.abs());
                peak_r = peak_r.max(s.r.abs());
                rms_acc += 0.5 * ((s.l as f64).powi(2) + (s.r as f64).powi(2));
                if s.l.abs() >= 0.999 || s.r.abs() >= 0.999 {
                    block_clipped = true;
                }

                if req.is_live {
                    if let Some(sg_idx) = assigned_sub {
                        subgroup_mixes[sg_idx][i].l += s.l;
                        subgroup_mixes[sg_idx][i].r += s.r;
                    } else if req.props.route_main {
                        master_mix[i].l += s.l;
                        master_mix[i].r += s.r;
                    }
                }
                if req.is_preview {
                    preview_mix[i].l += s.l;
                    preview_mix[i].r += s.r;
                }
                if mon_gain > 0.0 {
                    let (ml, mr) = if is_pfl_channel { (pre_l, pre_r) } else { (s.l, s.r) };
                    monitor_mix[i].l += ml * mon_gain;
                    monitor_mix[i].r += mr * mon_gain;
                }
            }

            // Post-fader aux sends
            if !muted {
                for send in &req.props.aux_sends {
                    if send.enabled && !send.pre_fader {
                        if let Some(aux_buf) = aux_mixes.get_mut(send.aux_index) {
                            let sg = db_to_linear(send.level_db.clamp(-60.0, 6.0));
                            for (i, s) in block.iter().enumerate() {
                                aux_buf[i].l += s.l * sg;
                                aux_buf[i].r += s.r * sg;
                            }
                        }
                    }
                }
            }

            let clip_cnt = channel_clip_counts.entry(req.layer_id).or_insert(0);
            if block_clipped {
                *clip_cnt = clip_cnt.saturating_add(1);
            }
            channel_meters.insert(
                req.layer_id,
                ChannelMeter {
                    left_db: linear_to_db(peak_l),
                    right_db: linear_to_db(peak_r),
                    left_peak_db: linear_to_db(peak_l),
                    right_peak_db: linear_to_db(peak_r),
                    rms_db: linear_to_db((rms_acc / BLOCK_FRAMES as f64).sqrt() as f32),
                    gain_reduction_db: gr_db,
                    clipped: block_clipped,
                    clip_count: *clip_cnt,
                },
            );

            if stems_active && req.props.route_record {
                let label = if req.channel_name.is_empty() {
                    format!("Ch_{}", &req.layer_id.to_string()[..6])
                } else {
                    req.channel_name.clone()
                };
                stem_blocks.push((label, block));
            }
        }

        // Subgroups -> Master, Aux buses (Aux 2+ may return to Master)
        let mut subgroup_meters = Vec::with_capacity(subgroup_mixes.len());
        for (idx, buf) in subgroup_mixes.iter_mut().enumerate() {
            let cfg = &master.subgroups[idx];
            let to_main = cfg.route_to_main;
            subgroup_meters.push(sum_bus(buf, cfg.volume, cfg.muted, to_main.then_some(&mut master_mix)));
            if stems_active && cfg.route_to_record {
                stem_blocks.push((format!("Bus_{}", cfg.name), buf.clone()));
            }
        }
        let mut aux_meters = Vec::with_capacity(aux_mixes.len());
        for (idx, buf) in aux_mixes.iter_mut().enumerate() {
            let cfg = &master.aux_buses[idx];
            let to_main = cfg.route_to_main && idx > 0;
            aux_meters.push(sum_bus(buf, cfg.volume, cfg.muted, to_main.then_some(&mut master_mix)));
            if stems_active && cfg.route_to_record {
                stem_blocks.push((format!("Aux_{}", cfg.name), buf.clone()));
            }
        }

        // Run Master DSP chain
        master_dsp.process_buffer(&mut master_mix, 0.0, &master.master_fx_rack);

        let mut m_peak_l = 0.0_f32;
        let mut m_peak_r = 0.0_f32;
        let mut m_rms_acc = 0.0_f64;
        let mut p_peak_l = 0.0_f32;
        let mut p_peak_r = 0.0_f32;
        let mut final_master = vec![StereoSample::default(); BLOCK_FRAMES];

        let mut pcm_s16 = Vec::with_capacity(BLOCK_FRAMES * 2);
        let mut mon_bytes = Vec::with_capacity(BLOCK_FRAMES * 4);

        for i in 0..BLOCK_FRAMES {
            let ml = (master_mix[i].l * m_gain).clamp(-1.0, 1.0);
            let mr = (master_mix[i].r * m_gain).clamp(-1.0, 1.0);
            final_master[i] = StereoSample { l: ml, r: mr };
            m_peak_l = m_peak_l.max(ml.abs());
            m_peak_r = m_peak_r.max(mr.abs());
            m_rms_acc += 0.5 * ((ml as f64).powi(2) + (mr as f64).powi(2));

            let pl = (preview_mix[i].l * p_gain).clamp(-1.0, 1.0);
            let pr = (preview_mix[i].r * p_gain).clamp(-1.0, 1.0);
            p_peak_l = p_peak_l.max(pl.abs());
            p_peak_r = p_peak_r.max(pr.abs());

            pcm_s16.push((ml * 32767.0).round() as i16);
            pcm_s16.push((mr * 32767.0).round() as i16);

            let mon_l = if monitor_mix[i].l.is_finite() { monitor_mix[i].l.clamp(-1.0, 1.0) } else { 0.0 };
            let mon_r = if monitor_mix[i].r.is_finite() { monitor_mix[i].r.clamp(-1.0, 1.0) } else { 0.0 };
            let ol = (mon_l * 32767.0).round() as i16;
            let or = (mon_r * 32767.0).round() as i16;
            mon_bytes.extend_from_slice(&ol.to_le_bytes());
            mon_bytes.extend_from_slice(&or.to_le_bytes());
        }

        // Non-blocking multitrack stem writes (Master + isolated channels + buses)
        if stems_active {
            if let Some(rec) = stem_recorder.lock().as_mut() {
                rec.push_track_block("00_Master_Mix", &final_master);
                for (name, blk) in stem_blocks {
                    rec.push_track_block(&name, &blk);
                }
            }
        }
        let dsp_load_pct = (tick_start.elapsed().as_secs_f32() / 0.020 * 100.0).clamp(0.0, 100.0);
        let loudness = ebu_meter.process_block(&final_master, dsp_load_pct);

        // Feedback detection ONLY applies when a live microphone device is active alongside speaker monitoring
        // (prevents false-triggering on mastered .mp4 music/videos that peak near 0 dBFS!)
        let has_live_mic = reqs
            .iter()
            .any(|r| r.is_live && matches!(r.source, AudioSourceSpec::Device(_)));
        let mut feedback_triggered = false;
        if master.feedback_detection
            && has_live_mic
            && master.master_monitor_on
            && (m_peak_l > 0.97 || m_peak_r > 0.97)
        {
            feedback_frames += 1;
            if feedback_frames > 30 {
                feedback_triggered = true;
                feedback_frames = 0;
            }
        } else {
            feedback_frames = 0;
        }

        // Publish live audio meters
        *meters.write() = AudioMetersSnapshot {
            channels: channel_meters,
            subgroup_meters,
            aux_meters,
            preview_meter: ChannelMeter {
                left_db: linear_to_db(p_peak_l),
                right_db: linear_to_db(p_peak_r),
                left_peak_db: linear_to_db(p_peak_l),
                right_peak_db: linear_to_db(p_peak_r),
                ..Default::default()
            },
            master_meter: ChannelMeter {
                left_db: linear_to_db(m_peak_l),
                right_db: linear_to_db(m_peak_r),
                left_peak_db: linear_to_db(m_peak_l),
                right_peak_db: linear_to_db(m_peak_r),
                rms_db: linear_to_db((m_rms_acc / BLOCK_FRAMES as f64).sqrt() as f32),
                gain_reduction_db: 0.0,
                clipped: m_peak_l >= 0.999 || m_peak_r >= 0.999,
                clip_count: loudness.clip_count,
            },
            loudness,
            feedback_triggered,
        };

        // Fan out mixed 48kHz stereo S16LE PCM to all active recording/streaming encoders
        {
            let mut subs = pcm_subscribers.write();
            subs.retain(|tx| match tx.try_send(pcm_s16.clone()) {
                Ok(()) => true,
                Err(crossbeam_channel::TrySendError::Full(_)) => true,
                Err(crossbeam_channel::TrySendError::Disconnected(_)) => false,
            });
        }

        // Real local speaker/headphone monitoring whenever active audio sources exist and monitoring is enabled
        let has_any_audio_sources = !reqs.is_empty();
        let want_monitor = has_any_audio_sources
            && (master.master_monitor_on
                || master.preview_monitor_on
                || reqs.iter().any(|r| r.props.monitor));
        if want_monitor && !feedback_triggered {
            let need_spawn = monitor_sink.is_none() || monitor_sink_device != master.playback_device;
            if need_spawn && last_sink_attempt.elapsed() >= Duration::from_secs(1) {
                last_sink_attempt = Instant::now();
                if let Some(mut old) = monitor_sink.take() {
                    let _ = old.kill();
                    let _ = old.wait();
                }
                monitor_sink_device = master.playback_device.clone();
                monitor_sink = spawn_monitor_sink(&monitor_sink_device);
            }
            if let Some(child) = &mut monitor_sink {
                if let Some(stdin) = &mut child.stdin {
                    if stdin.write_all(&mon_bytes).is_err() {
                        let _ = child.kill();
                        let _ = child.wait();
                        monitor_sink = None;
                    }
                }
            }
        } else if let Some(mut old) = monitor_sink.take() {
            let _ = old.kill();
            let _ = old.wait();
        }

        // Clock-locked 20ms pacing (50.00 blocks/sec exact) — eliminates cumulative thread::sleep drift
        // that previously starved `paplay` / PipeWire and caused 'sss' crackling & dropouts!
        next_tick += Duration::from_millis(20);
        let now = Instant::now();
        if next_tick > now {
            thread::sleep(next_tick - now);
        } else if now.duration_since(next_tick) > Duration::from_millis(120) {
            next_tick = now;
        }
    }

    for (_, w) in workers {
        w.stop.store(true, Ordering::Relaxed);
    }
    if let Some(mut old) = monitor_sink {
        let _ = old.kill();
        let _ = old.wait();
    }
}

/// Apply bus gain/mute, optionally sum into a parent mix, and return the bus meter
fn sum_bus(
    buf: &mut [StereoSample],
    volume: f32,
    muted: bool,
    mut parent: Option<&mut Vec<StereoSample>>,
) -> ChannelMeter {
    let g = if muted { 0.0 } else { volume };
    let (mut pl, mut pr, mut acc) = (0.0_f32, 0.0_f32, 0.0_f64);
    for (i, s) in buf.iter_mut().enumerate() {
        s.l *= g;
        s.r *= g;
        pl = pl.max(s.l.abs());
        pr = pr.max(s.r.abs());
        acc += 0.5 * ((s.l as f64).powi(2) + (s.r as f64).powi(2));
        if let Some(p) = parent.as_deref_mut() {
            p[i].l += s.l;
            p[i].r += s.r;
        }
    }
    ChannelMeter {
        left_db: linear_to_db(pl),
        right_db: linear_to_db(pr),
        left_peak_db: linear_to_db(pl),
        right_peak_db: linear_to_db(pr),
        rms_db: linear_to_db((acc / buf.len().max(1) as f64).sqrt() as f32),
        gain_reduction_db: 0.0,
        clipped: pl >= 0.999 || pr >= 0.999,
        clip_count: 0,
    }
}

/// Spawn native OS audio playback sink with automatic fallback (Linux: paplay -> pw-cat -> ffplay; macOS/Win: ffplay)
#[allow(unused_variables)]
fn spawn_monitor_sink(device: &str) -> Option<Child> {
    #[cfg(target_os = "linux")]
    {
        // 1. PulseAudio / PipeWire-Pulse (`paplay`) — 160ms buffer prevents underruns on Bluetooth & busy CPUs
        let mut pa = Command::new("paplay");
        pa.args([
            "--raw",
            "--format=s16le",
            "--rate=48000",
            "--channels=2",
            "--latency-msec=160",
            "--client-name=LeloStream",
        ]);
        if !device.is_empty() && device != "Default Output" && device != "@DEFAULT_SINK@" {
            pa.args(["--device", device]);
        }
        pa.stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if let Ok(c) = pa.spawn() {
            return Some(c);
        }

        // 2. Native PipeWire (`pw-cat --playback`)
        let mut pw = Command::new("pw-cat");
        pw.args([
            "--playback",
            "--raw",
            "--format=s16",
            "--rate=48000",
            "--channels=2",
            "--latency=160ms",
            "-",
        ]);
        pw.stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if let Ok(c) = pw.spawn() {
            return Some(c);
        }
    }

    // 3. Cross-platform fallback (`ffplay` on macOS, Windows, or Linux without PA/PW)
    let mut ff = Command::new("ffplay");
    ff.args([
        "-nodisp",
        "-loglevel",
        "quiet",
        "-f",
        "s16le",
        "-ar",
        "48000",
        "-ac",
        "2",
        "-i",
        "pipe:0",
    ]);
    ff.stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    ff.spawn().ok()
}

fn spawn_audio_worker(source: AudioSourceSpec) -> CaptureWorker {
    let source_key = source.source_key();
    let stop = Arc::new(AtomicBool::new(false));
    let initial_playing = match &source {
        AudioSourceSpec::MediaFile { playing, .. } => *playing,
        _ => true,
    };
    let initial_pos_ms = match &source {
        AudioSourceSpec::MediaFile { position_secs, .. } => (position_secs.max(0.0) * 1000.0) as u64,
        _ => 0,
    };
    let initial_speed = match &source {
        AudioSourceSpec::MediaFile { speed, .. } => (speed.clamp(0.25, 4.0) * 100.0).round() as u64,
        _ => 100,
    };
    let playing = Arc::new(AtomicBool::new(initial_playing));
    let speed_x100 = Arc::new(AtomicU64::new(initial_speed));
    let decoded_pos_ms = Arc::new(AtomicU64::new(initial_pos_ms));
    let seek_request_ms = Arc::new(RwLock::new(None::<u64>));
    let queue = Arc::new(RwLock::new(VecDeque::with_capacity(BLOCK_FRAMES * 12)));

    let stop_t = stop.clone();
    let playing_t = playing.clone();
    let speed_t = speed_x100.clone();
    let pos_t = decoded_pos_ms.clone();
    let seek_t = seek_request_ms.clone();
    let q_t = queue.clone();

    let handle = thread::Builder::new()
        .name("wc-audio-src".into())
        .spawn(move || {
            // Pure-Rust real-time calibration sine generator (zero subprocess overhead)
            if let AudioSourceSpec::TestTone { freq_hz, level_dbfs } = source {
                let amp = db_to_linear(level_dbfs.clamp(-60.0, 0.0));
                let two_pi = 2.0 * std::f32::consts::PI;
                let phase_inc = two_pi * freq_hz.clamp(20.0, 20000.0) / SAMPLE_RATE;
                let mut phase = 0.0_f32;
                while !stop_t.load(Ordering::Relaxed) {
                    {
                        let mut q = q_t.write();
                        if q.len() < BLOCK_FRAMES * 4 {
                            for _ in 0..BLOCK_FRAMES {
                                let v = phase.sin() * amp;
                                phase = (phase + phase_inc) % two_pi;
                                q.push_back(StereoSample { l: v, r: v });
                            }
                        }
                    }
                    thread::sleep(Duration::from_millis(18));
                }
                return;
            }

            let mut raw = vec![0u8; BLOCK_FRAMES * 8]; // 2 channels * 4 bytes (f32le)

            while !stop_t.load(Ordering::Relaxed) {
                if !playing_t.load(Ordering::Relaxed) {
                    thread::sleep(Duration::from_millis(25));
                    continue;
                }

                let start_ms = seek_t
                    .write()
                    .take()
                    .unwrap_or_else(|| pos_t.load(Ordering::Relaxed));
                let cur_speed_x100 = speed_t.load(Ordering::Relaxed).clamp(25, 400);

                let mut cmd = match &source {
                    AudioSourceSpec::Device(dev_t) => build_device_capture_cmd(dev_t),
                    AudioSourceSpec::MediaFile { path, .. } => {
                        let mut c = Command::new("ffmpeg");
                        c.args(["-hide_banner", "-loglevel", "error", "-re"]);
                        if start_ms > 50 {
                            c.args(["-ss", &format!("{:.3}", start_ms as f64 / 1000.0)]);
                        }
                        c.args(["-i", path, "-vn"]);
                        if cur_speed_x100 != 100 {
                            let spd = cur_speed_x100 as f32 / 100.0;
                            let filter = if spd < 0.5 {
                                format!("atempo=0.5,atempo={:.3}", (spd / 0.5).clamp(0.5, 2.0))
                            } else if spd > 2.0 {
                                format!("atempo=2.0,atempo={:.3}", (spd / 2.0).clamp(0.5, 2.0))
                            } else {
                                format!("atempo={spd:.3}")
                            };
                            c.args(["-af", &filter]);
                        }
                        c.args(["-f", "f32le", "-ar", "48000", "-ac", "2", "pipe:1"]);
                        c
                    }
                    AudioSourceSpec::TestTone { .. } => return,
                    AudioSourceSpec::NetworkStream { url } => {
                        let mut c = Command::new("ffmpeg");
                        c.args([
                            "-hide_banner",
                            "-loglevel",
                            "error",
                            "-i",
                            url,
                            "-vn",
                            "-f",
                            "f32le",
                            "-ar",
                            "48000",
                            "-ac",
                            "2",
                            "pipe:1",
                        ]);
                        c
                    }
                };

                cmd.stdin(Stdio::null())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::null());

                let mut child = match cmd.spawn() {
                    Ok(c) => c,
                    Err(_) => {
                        thread::sleep(Duration::from_secs(2));
                        continue;
                    }
                };

                let mut total_blocks = 0u64;
                let mut cur_pos_ms = start_ms;

                if let Some(mut stdout) = child.stdout.take() {
                    while !stop_t.load(Ordering::Relaxed) {
                        // Pause, Seek, or Speed change cleanly restarts FFmpeg at the exact position
                        if !playing_t.load(Ordering::Relaxed) {
                            break;
                        }
                        if seek_t.read().is_some()
                            || speed_t.load(Ordering::Relaxed).clamp(25, 400) != cur_speed_x100
                        {
                            break;
                        }

                        if read_exact_or_stop(&mut stdout, &mut raw, &stop_t).is_err() {
                            break;
                        }
                        total_blocks += 1;
                        let step_ms = (20 * cur_speed_x100) / 100;
                        cur_pos_ms = cur_pos_ms.saturating_add(step_ms.max(1));
                        pos_t.store(cur_pos_ms, Ordering::Relaxed);

                        let mut q = q_t.write();
                        for chunk in raw.chunks_exact(8) {
                            let l = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
                            let r = f32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
                            q.push_back(StereoSample { l, r });
                        }
                        while q.len() > BLOCK_FRAMES * 18 {
                            q.pop_front();
                        }
                    }
                }

                let _ = child.kill();
                let _ = child.wait();

                if !stop_t.load(Ordering::Relaxed) {
                    if matches!(source, AudioSourceSpec::MediaFile { .. }) {
                        if !playing_t.load(Ordering::Relaxed) {
                            // Stay at current position when paused
                            pos_t.store(cur_pos_ms, Ordering::Relaxed);
                        } else if seek_t.read().is_none()
                            && speed_t.load(Ordering::Relaxed).clamp(25, 400) == cur_speed_x100
                        {
                            if total_blocks == 0 {
                                // Video file has no audio track — sleep quietly instead of busy-looping
                                thread::sleep(Duration::from_secs(3));
                            } else {
                                // Clean EOF loop back to beginning of media file
                                pos_t.store(0, Ordering::Relaxed);
                            }
                        }
                    } else {
                        thread::sleep(Duration::from_secs(1));
                    }
                }
            }
        })
        .ok();

    CaptureWorker {
        source_key,
        stop,
        playing,
        speed_x100,
        decoded_pos_ms,
        seek_request_ms,
        queue,
        _handle: handle,
    }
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

fn build_device_capture_cmd(dev_t: &str) -> Command {
    #[cfg(target_os = "linux")]
    {
        let mut c = Command::new("parec");
        c.args([
            "--format=float32le",
            "--rate=48000",
            "--channels=2",
            "--latency-msec=20",
        ]);
        if !dev_t.is_empty() && dev_t != "@DEFAULT_SOURCE@" {
            c.args(["--device", dev_t]);
        }
        c
    }
    #[cfg(target_os = "macos")]
    {
        let mut c = Command::new("ffmpeg");
        let inp = if dev_t.is_empty() { ":0" } else { dev_t };
        c.args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-f",
            "avfoundation",
            "-i",
            inp,
            "-f",
            "f32le",
            "-ar",
            "48000",
            "-ac",
            "2",
            "pipe:1",
        ]);
        c
    }
    #[cfg(target_os = "windows")]
    {
        let mut c = Command::new("ffmpeg");
        let inp = if dev_t.is_empty() {
            "audio=default"
        } else {
            dev_t
        };
        c.args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-f",
            "dshow",
            "-i",
            inp,
            "-f",
            "f32le",
            "-ar",
            "48000",
            "-ac",
            "2",
            "pipe:1",
        ]);
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_file_audio_decodes_and_drives_live_meters() {
        let tmp_mp4 = std::env::temp_dir().join(format!("wc_audio_test_{}.mp4", Uuid::new_v4()));
        // Generate a real 1.5s video+440Hz tone MP4 via FFmpeg
        let ok = Command::new("ffmpeg")
            .args([
                "-y",
                "-hide_banner",
                "-loglevel",
                "error",
                "-f",
                "lavfi",
                "-i",
                "color=c=blue:s=160x90:d=1.5",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:sample_rate=48000:duration=1.5",
                "-c:v",
                "libx264",
                "-c:a",
                "aac",
                "-shortest",
                &tmp_mp4.to_string_lossy(),
            ])
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        assert!(ok, "ffmpeg test media generation failed");

        let engine = AudioEngine::new();
        let rx = engine.subscribe_master_pcm();
        let layer_id = Uuid::new_v4();

        let mut master = MasterAudioState::default();
        master.master_monitor_on = false;
        master.preview_monitor_on = false;

        engine.update_routing(
            vec![ChannelMixRequest {
                layer_id,
                channel_name: "Test_MP4_Audio".into(),
                source: AudioSourceSpec::MediaFile {
                    path: tmp_mp4.to_string_lossy().to_string(),
                    playing: true,
                    position_secs: 0.0,
                    speed: 1.0,
                },
                is_live: true,
                is_preview: true,
                props: AudioLayerProperties::default(),
            }],
            master,
        );

        let mut max_peak_i16 = 0i32;
        let mut max_master_db = -90.0_f32;
        let mut max_preview_db = -90.0_f32;
        let deadline = Instant::now() + Duration::from_secs(3);
        while Instant::now() < deadline {
            if let Ok(block) = rx.recv_timeout(Duration::from_millis(50)) {
                for s in block {
                    max_peak_i16 = max_peak_i16.max((s as i32).abs());
                }
            }
            let snap = engine.meters_snapshot();
            max_master_db = max_master_db.max(snap.master_meter.left_db);
            max_preview_db = max_preview_db.max(snap.preview_meter.left_db);
            if max_peak_i16 > 2000 && max_master_db > -25.0 && max_preview_db > -25.0 {
                break;
            }
        }

        let _ = std::fs::remove_file(&tmp_mp4);
        assert!(
            max_peak_i16 > 2000,
            "expected decoded audio PCM from MP4 video file, got peak={max_peak_i16}"
        );
        assert!(
            max_master_db > -25.0 && max_preview_db > -25.0,
            "expected live & preview audio meters > -25 dB, got master={max_master_db} preview={max_preview_db}"
        );
    }
}
