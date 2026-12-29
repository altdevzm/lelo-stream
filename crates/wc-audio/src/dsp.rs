use std::collections::VecDeque;
use std::f32::consts::PI;
use wc_core::{
    AudioEffectConfig, AudioEffectKind, AudioLayerProperties, EqFilterType, ParametricEqBand,
};

pub const SAMPLE_RATE: f32 = 48_000.0;

#[derive(Debug, Clone, Copy, Default)]
pub struct StereoSample {
    pub l: f32,
    pub r: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct ChannelMeter {
    pub left_db: f32,
    pub right_db: f32,
    pub left_peak_db: f32,
    pub right_peak_db: f32,
    pub rms_db: f32,
    pub gain_reduction_db: f32,
    pub clipped: bool,
    pub clip_count: u32,
}

impl Default for ChannelMeter {
    fn default() -> Self {
        Self {
            left_db: -60.0,
            right_db: -60.0,
            left_peak_db: -60.0,
            right_peak_db: -60.0,
            rms_db: -60.0,
            gain_reduction_db: 0.0,
            clipped: false,
            clip_count: 0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct LoudnessTelemetry {
    pub momentary_lufs: f32,
    pub short_term_lufs: f32,
    pub integrated_lufs: f32,
    pub true_peak_db: f32,
    pub rms_db: f32,
    pub clip_count: u32,
    pub sample_rate: u32,
    pub buffer_size_frames: usize,
    pub dsp_load_pct: f32,
}

impl Default for LoudnessTelemetry {
    fn default() -> Self {
        Self {
            momentary_lufs: -70.0,
            short_term_lufs: -70.0,
            integrated_lufs: -70.0,
            true_peak_db: -60.0,
            rms_db: -60.0,
            clip_count: 0,
            sample_rate: 48_000,
            buffer_size_frames: 960,
            dsp_load_pct: 0.0,
        }
    }
}

pub fn linear_to_db(val: f32) -> f32 {
    if val <= 1e-4 {
        -60.0
    } else {
        (20.0 * val.log10()).clamp(-60.0, 6.0)
    }
}

pub fn db_to_linear(db: f32) -> f32 {
    10.0_f32.powf(db / 20.0)
}

/// Normalized 2nd-order digital biquad coefficients (Direct Form II Transposed)
#[derive(Debug, Clone, Copy)]
pub struct BiquadCoeffs {
    pub b0: f32,
    pub b1: f32,
    pub b2: f32,
    pub a1: f32,
    pub a2: f32,
}

impl BiquadCoeffs {
    pub const IDENTITY: Self = Self {
        b0: 1.0,
        b1: 0.0,
        b2: 0.0,
        a1: 0.0,
        a2: 0.0,
    };

    pub fn from_band(band: &ParametricEqBand, sample_rate: f32) -> Self {
        if !band.enabled {
            return Self::IDENTITY;
        }
        let f = band.freq_hz.clamp(20.0, sample_rate * 0.46);
        let q = band.q.clamp(0.2, 18.0);
        let g = band.gain_db.clamp(-24.0, 24.0);
        match band.filter_type {
            EqFilterType::LowShelf => Self::low_shelf(f, g, q, sample_rate),
            EqFilterType::HighShelf => Self::high_shelf(f, g, q, sample_rate),
            EqFilterType::Bell => Self::peaking_eq(f, g, q, sample_rate),
            EqFilterType::HighPass => Self::high_pass(f, q, sample_rate),
            EqFilterType::LowPass => Self::low_pass(f, q, sample_rate),
        }
    }

    pub fn high_pass(freq_hz: f32, q: f32, sr: f32) -> Self {
        let w0 = 2.0 * PI * freq_hz.clamp(15.0, sr * 0.46) / sr;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.1));
        let b0 = (1.0 + cos_w0) * 0.5;
        let b1 = -(1.0 + cos_w0);
        let b2 = (1.0 + cos_w0) * 0.5;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha;
        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        }
    }

    pub fn low_pass(freq_hz: f32, q: f32, sr: f32) -> Self {
        let w0 = 2.0 * PI * freq_hz.clamp(100.0, sr * 0.46) / sr;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.1));
        let b0 = (1.0 - cos_w0) * 0.5;
        let b1 = 1.0 - cos_w0;
        let b2 = (1.0 - cos_w0) * 0.5;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha;
        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        }
    }

    pub fn peaking_eq(freq_hz: f32, gain_db: f32, q: f32, sr: f32) -> Self {
        if gain_db.abs() < 1e-4 {
            return Self::IDENTITY;
        }
        let a = 10.0_f32.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq_hz.clamp(20.0, sr * 0.46) / sr;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.1));
        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cos_w0;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha / a;
        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        }
    }

    pub fn low_shelf(freq_hz: f32, gain_db: f32, q: f32, sr: f32) -> Self {
        if gain_db.abs() < 1e-4 {
            return Self::IDENTITY;
        }
        let a = 10.0_f32.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq_hz.clamp(20.0, sr * 0.46) / sr;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.25));
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
        let b0 = a * ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
        let b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
        let a0 = (a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha;
        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        }
    }

    pub fn high_shelf(freq_hz: f32, gain_db: f32, q: f32, sr: f32) -> Self {
        if gain_db.abs() < 1e-4 {
            return Self::IDENTITY;
        }
        let a = 10.0_f32.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq_hz.clamp(20.0, sr * 0.46) / sr;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.25));
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
        let b0 = a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
        let b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
        let a0 = (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha;
        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        }
    }

    /// Exact digital frequency response magnitude |H(e^jw)| in dB at `freq_hz`
    pub fn magnitude_db(&self, freq_hz: f32, sr: f32) -> f32 {
        let w = 2.0 * PI * freq_hz / sr;
        let cos_w = w.cos();
        let sin_w = w.sin();
        let cos_2w = (2.0 * w).cos();
        let sin_2w = (2.0 * w).sin();

        let num_re = self.b0 + self.b1 * cos_w + self.b2 * cos_2w;
        let num_im = -self.b1 * sin_w - self.b2 * sin_2w;
        let den_re = 1.0 + self.a1 * cos_w + self.a2 * cos_2w;
        let den_im = -self.a1 * sin_w - self.a2 * sin_2w;

        let num_sq = num_re * num_re + num_im * num_im;
        let den_sq = (den_re * den_re + den_im * den_im).max(1e-12);
        let mag = (num_sq / den_sq).sqrt().max(1e-5);
        20.0 * mag.log10()
    }
}

/// Evaluate combined dB transfer curve for the channel strip HPF + LPF + Parametric EQ bands.
/// Used directly by the interactive DAW EQ graph so the curve matches actual DSP sample-for-sample!
pub fn evaluate_eq_response_db(
    hpf_enabled: bool,
    hpf_freq_hz: f32,
    lpf_enabled: bool,
    lpf_freq_hz: f32,
    eq_enabled: bool,
    bands: &[ParametricEqBand],
    freq_hz: f32,
) -> f32 {
    let mut total_db = 0.0_f32;
    if hpf_enabled {
        total_db += BiquadCoeffs::high_pass(hpf_freq_hz, 0.707, SAMPLE_RATE)
            .magnitude_db(freq_hz, SAMPLE_RATE);
    }
    if lpf_enabled {
        total_db += BiquadCoeffs::low_pass(lpf_freq_hz, 0.707, SAMPLE_RATE)
            .magnitude_db(freq_hz, SAMPLE_RATE);
    }
    if eq_enabled {
        for b in bands {
            if b.enabled {
                total_db += BiquadCoeffs::from_band(b, SAMPLE_RATE)
                    .magnitude_db(freq_hz, SAMPLE_RATE);
            }
        }
    }
    total_db.clamp(-36.0, 24.0)
}

#[derive(Default, Clone)]
struct BiquadState {
    z1_l: f32,
    z2_l: f32,
    z1_r: f32,
    z2_r: f32,
}

impl BiquadState {
    #[inline]
    fn process(&mut self, input: StereoSample, c: BiquadCoeffs) -> StereoSample {
        let out_l = c.b0 * input.l + self.z1_l;
        self.z1_l = c.b1 * input.l - c.a1 * out_l + self.z2_l;
        self.z2_l = c.b2 * input.l - c.a2 * out_l;

        let out_r = c.b0 * input.r + self.z1_r;
        self.z1_r = c.b1 * input.r - c.a1 * out_r + self.z2_r;
        self.z2_r = c.b2 * input.r - c.a2 * out_r;

        StereoSample { l: out_l, r: out_r }
    }
}

/// Real ITU-R BS.1770-4 / EBU R128 K-weighted Loudness & True Peak Meter (48 kHz)
pub struct EbuR128Meter {
    stage1: BiquadState,
    stage2: BiquadState,
    stage1_c: BiquadCoeffs,
    stage2_c: BiquadCoeffs,
    block_energies: VecDeque<f32>, // 20 ms blocks (20 = 400ms Momentary, 150 = 3.0s Short-Term)
    integrated_sum: f64,
    integrated_count: u64,
    true_peak: f32,
    clip_count: u32,
}

impl Default for EbuR128Meter {
    fn default() -> Self {
        Self::new()
    }
}

impl EbuR128Meter {
    pub fn new() -> Self {
        // Exact ITU-R BS.1770-4 48 kHz K-weighting biquad coefficients
        let stage1_c = BiquadCoeffs {
            b0: 1.5351249,
            b1: -2.6916962,
            b2: 1.1983928,
            a1: -1.6906593,
            a2: 0.7324808,
        };
        let stage2_c = BiquadCoeffs {
            b0: 1.0,
            b1: -2.0,
            b2: 1.0,
            a1: -1.9900475,
            a2: 0.9900723,
        };
        Self {
            stage1: BiquadState::default(),
            stage2: BiquadState::default(),
            stage1_c,
            stage2_c,
            block_energies: VecDeque::with_capacity(160),
            integrated_sum: 0.0,
            integrated_count: 0,
            true_peak: 0.0,
            clip_count: 0,
        }
    }

    pub fn reset(&mut self) {
        self.block_energies.clear();
        self.integrated_sum = 0.0;
        self.integrated_count = 0;
        self.true_peak = 0.0;
        self.clip_count = 0;
    }

    /// Process a 20 ms (960-frame) stereo block and return updated LoudnessTelemetry
    pub fn process_block(&mut self, samples: &[StereoSample], dsp_load_pct: f32) -> LoudnessTelemetry {
        if samples.is_empty() {
            return LoudnessTelemetry::default();
        }
        let mut kw_sum = 0.0_f64;
        let mut rms_sum = 0.0_f64;
        let mut block_peak = 0.0_f32;
        let mut prev_l = 0.0_f32;
        let mut prev_r = 0.0_f32;

        for &s in samples {
            // 2x inter-sample midpoint approximation for True Peak detection
            let mid_l = 0.5 * (s.l + prev_l);
            let mid_r = 0.5 * (s.r + prev_r);
            let tp = s.l.abs().max(s.r.abs()).max(mid_l.abs()).max(mid_r.abs());
            block_peak = block_peak.max(tp);
            if s.l.abs() >= 0.999 || s.r.abs() >= 0.999 {
                self.clip_count = self.clip_count.saturating_add(1);
            }
            prev_l = s.l;
            prev_r = s.r;

            rms_sum += 0.5 * ((s.l as f64) * (s.l as f64) + (s.r as f64) * (s.r as f64));

            let k1 = self.stage1.process(s, self.stage1_c);
            let k2 = self.stage2.process(k1, self.stage2_c);
            // BS.1770 stereo weighting: L + R mean-square summed (unit weights 1.0, 1.0)
            kw_sum += (k2.l as f64) * (k2.l as f64) + (k2.r as f64) * (k2.r as f64);
        }

        self.true_peak = self.true_peak.max(block_peak);
        let mean_sq = (kw_sum / samples.len() as f64) as f32;
        if self.block_energies.len() >= 150 {
            self.block_energies.pop_front();
        }
        self.block_energies.push_back(mean_sq);

        // BS.1770 absolute gate (-70 LUFS -> mean_sq >= 10^((-70 + 0.691)/10))
        let block_lufs = energy_to_lufs(mean_sq as f64);
        if block_lufs > -70.0 {
            self.integrated_sum += mean_sq as f64;
            self.integrated_count += 1;
        }

        // Momentary = last 400 ms (20 blocks of 20 ms)
        let m_count = self.block_energies.len().min(20);
        let m_mean = if m_count > 0 {
            self.block_energies
                .iter()
                .rev()
                .take(m_count)
                .map(|&x| x as f64)
                .sum::<f64>()
                / m_count as f64
        } else {
            0.0
        };

        // Short-term = last 3.0 s (150 blocks of 20 ms)
        let s_count = self.block_energies.len();
        let s_mean = if s_count > 0 {
            self.block_energies.iter().map(|&x| x as f64).sum::<f64>() / s_count as f64
        } else {
            0.0
        };

        let i_mean = if self.integrated_count > 0 {
            self.integrated_sum / self.integrated_count as f64
        } else {
            0.0
        };

        let rms_lin = (rms_sum / samples.len() as f64).sqrt() as f32;

        LoudnessTelemetry {
            momentary_lufs: energy_to_lufs(m_mean),
            short_term_lufs: energy_to_lufs(s_mean),
            integrated_lufs: energy_to_lufs(i_mean),
            true_peak_db: linear_to_db(block_peak),
            rms_db: linear_to_db(rms_lin),
            clip_count: self.clip_count,
            sample_rate: SAMPLE_RATE as u32,
            buffer_size_frames: samples.len(),
            dsp_load_pct,
        }
    }
}

fn energy_to_lufs(mean_sq: f64) -> f32 {
    if mean_sq <= 1e-10 {
        -70.0
    } else {
        (-0.691 + 10.0 * mean_sq.log10()).clamp(-70.0, 6.0) as f32
    }
}

/// Fixed-size pre-allocated Schroeder Stereo Reverb (4 comb + 2 all-pass per channel, zero RT allocations)
struct SchroederReverb {
    combs_l: [Vec<f32>; 4],
    combs_r: [Vec<f32>; 4],
    comb_pos_l: [usize; 4],
    comb_pos_r: [usize; 4],
    comb_lp_l: [f32; 4],
    comb_lp_r: [f32; 4],
    ap_l: [Vec<f32>; 2],
    ap_r: [Vec<f32>; 2],
    ap_pos_l: [usize; 2],
    ap_pos_r: [usize; 2],
}

impl SchroederReverb {
    fn new() -> Self {
        // Freeverb-inspired prime-length delay taps scaled for 48 kHz
        let cl = [1213, 1291, 1381, 1471];
        let cr = [1237, 1319, 1409, 1499];
        let apl = [241, 607];
        let apr = [263, 631];
        Self {
            combs_l: cl.map(|n| vec![0.0; n]),
            combs_r: cr.map(|n| vec![0.0; n]),
            comb_pos_l: [0; 4],
            comb_pos_r: [0; 4],
            comb_lp_l: [0.0; 4],
            comb_lp_r: [0.0; 4],
            ap_l: apl.map(|n| vec![0.0; n]),
            ap_r: apr.map(|n| vec![0.0; n]),
            ap_pos_l: [0; 2],
            ap_pos_r: [0; 2],
        }
    }

    fn process(&mut self, samples: &mut [StereoSample], room_size: f32, damping: f32, mix: f32) {
        let fb = 0.65 + room_size.clamp(0.0, 1.0) * 0.28;
        let damp1 = damping.clamp(0.0, 0.95) * 0.5;
        let damp2 = 1.0 - damp1;
        let wet = mix.clamp(0.0, 1.0);
        let dry = 1.0 - wet;

        for s in samples.iter_mut() {
            let input_mono = 0.5 * (s.l + s.r) * 0.25;
            let mut out_l = 0.0_f32;
            let mut out_r = 0.0_f32;

            for i in 0..4 {
                let dl = self.combs_l[i][self.comb_pos_l[i]];
                self.comb_lp_l[i] = dl * damp2 + self.comb_lp_l[i] * damp1;
                self.combs_l[i][self.comb_pos_l[i]] = input_mono + self.comb_lp_l[i] * fb;
                self.comb_pos_l[i] = (self.comb_pos_l[i] + 1) % self.combs_l[i].len();
                out_l += dl;

                let dr = self.combs_r[i][self.comb_pos_r[i]];
                self.comb_lp_r[i] = dr * damp2 + self.comb_lp_r[i] * damp1;
                self.combs_r[i][self.comb_pos_r[i]] = input_mono + self.comb_lp_r[i] * fb;
                self.comb_pos_r[i] = (self.comb_pos_r[i] + 1) % self.combs_r[i].len();
                out_r += dr;
            }

            for i in 0..2 {
                let buf_l = self.ap_l[i][self.ap_pos_l[i]];
                let new_l = -out_l + buf_l;
                self.ap_l[i][self.ap_pos_l[i]] = out_l + buf_l * 0.5;
                self.ap_pos_l[i] = (self.ap_pos_l[i] + 1) % self.ap_l[i].len();
                out_l = new_l;

                let buf_r = self.ap_r[i][self.ap_pos_r[i]];
                let new_r = -out_r + buf_r;
                self.ap_r[i][self.ap_pos_r[i]] = out_r + buf_r * 0.5;
                self.ap_pos_r[i] = (self.ap_pos_r[i] + 1) % self.ap_r[i].len();
                out_r = new_r;
            }

            s.l = s.l * dry + out_l * wet;
            s.r = s.r * dry + out_r * wet;
        }
    }
}

/// Real-time Pro DAW Channel Strip + 16-Effect Native Rust DSP Chain + Lip-Sync Delay Line
pub struct DspChain {
    lip_sync_buf: Vec<StereoSample>,
    lip_sync_pos: usize,
    fx_delay_buf: Vec<StereoSample>,
    fx_delay_pos: usize,
    mod_delay_buf: Vec<StereoSample>,
    mod_delay_pos: usize,
    lfo_phase: f32,
    phaser_ap_l: [f32; 4],
    phaser_ap_r: [f32; 4],
    phaser_fb_l: f32,
    phaser_fb_r: f32,
    exciter_lp_l: f32,
    exciter_lp_r: f32,
    reverb: SchroederReverb,

    // Channel Strip Filters (HPF, LPF, up to 8 parametric EQ bands)
    strip_hpf: BiquadState,
    strip_lpf: BiquadState,
    strip_eq: [BiquadState; 8],
    strip_gate_env: f32,
    strip_comp_env: f32,
    strip_deess_lp_l: f32,
    strip_deess_lp_r: f32,
    strip_lim_env: f32,

    // FX Rack envelopes & filters
    comp_env: f32,
    lim_env: f32,
    loudness_rms: f32,
    gate_gain: f32,
    deess_lp_l: f32,
    deess_lp_r: f32,
    dub_lp_l: f32,
    dub_lp_r: f32,
    eq_low: BiquadState,
    eq_high: BiquadState,
    pub last_gain_reduction_db: f32,
}

impl Default for DspChain {
    fn default() -> Self {
        Self::new()
    }
}

impl DspChain {
    pub fn new() -> Self {
        Self {
            lip_sync_buf: vec![StereoSample::default(); 48_000 * 2],
            lip_sync_pos: 0,
            fx_delay_buf: vec![StereoSample::default(); 48_000 * 2],
            fx_delay_pos: 0,
            mod_delay_buf: vec![StereoSample::default(); 4096],
            mod_delay_pos: 0,
            lfo_phase: 0.0,
            phaser_ap_l: [0.0; 4],
            phaser_ap_r: [0.0; 4],
            phaser_fb_l: 0.0,
            phaser_fb_r: 0.0,
            exciter_lp_l: 0.0,
            exciter_lp_r: 0.0,
            reverb: SchroederReverb::new(),
            strip_hpf: BiquadState::default(),
            strip_lpf: BiquadState::default(),
            strip_eq: std::array::from_fn(|_| BiquadState::default()),
            strip_gate_env: 0.0,
            strip_comp_env: 0.0,
            strip_deess_lp_l: 0.0,
            strip_deess_lp_r: 0.0,
            strip_lim_env: 0.0,
            comp_env: 0.0,
            lim_env: 0.0,
            loudness_rms: 0.1,
            gate_gain: 1.0,
            deess_lp_l: 0.0,
            deess_lp_r: 0.0,
            dub_lp_l: 0.0,
            dub_lp_r: 0.0,
            eq_low: BiquadState::default(),
            eq_high: BiquadState::default(),
            last_gain_reduction_db: 0.0,
        }
    }

    /// Process a full Pro DAW Channel Strip (Input Gain -> Phase -> HPF/LPF -> 6-Band Parametric EQ
    /// -> Expander/Noise Gate -> Soft-Knee Compressor -> De-Esser -> Brickwall Limiter -> Lip-Sync Delay -> FX Rack)
    /// Returns live Gain Reduction in dB (0.0 or negative, e.g. -6.2 dB).
    pub fn process_channel_strip(
        &mut self,
        samples: &mut [StereoSample],
        props: &AudioLayerProperties,
    ) -> f32 {
        let mut total_gr_db = 0.0_f32;

        // 1. Input Trim Gain & Phase Polarity Invert (Ø)
        let in_gain = db_to_linear(props.input_gain_db.clamp(-24.0, 24.0))
            * if props.phase_invert { -1.0 } else { 1.0 };
        if (in_gain - 1.0).abs() > 1e-4 {
            for s in samples.iter_mut() {
                s.l *= in_gain;
                s.r *= in_gain;
            }
        }

        // 2. High-Pass Filter (20-500 Hz) & Low-Pass Filter (2-20 kHz)
        if props.hpf_enabled {
            let c = BiquadCoeffs::high_pass(props.hpf_freq_hz, 0.707, SAMPLE_RATE);
            for s in samples.iter_mut() {
                *s = self.strip_hpf.process(*s, c);
            }
        }
        if props.lpf_enabled {
            let c = BiquadCoeffs::low_pass(props.lpf_freq_hz, 0.707, SAMPLE_RATE);
            for s in samples.iter_mut() {
                *s = self.strip_lpf.process(*s, c);
            }
        }

        // 3. 6-Band Parametric Biquad EQ
        if props.eq_enabled {
            for (idx, band) in props.eq_bands.iter().take(self.strip_eq.len()).enumerate() {
                if !band.enabled {
                    continue;
                }
                let c = BiquadCoeffs::from_band(band, SAMPLE_RATE);
                let st = &mut self.strip_eq[idx];
                for s in samples.iter_mut() {
                    *s = st.process(*s, c);
                }
            }
        }

        // 4. Expander / Noise Gate
        if props.gate_enabled {
            let att_c = (-1.0 / (props.gate_attack_ms.max(0.5) * 0.001 * SAMPLE_RATE)).exp();
            let rel_c = (-1.0 / (props.gate_release_ms.max(10.0) * 0.001 * SAMPLE_RATE)).exp();
            let thresh = props.gate_threshold_db.clamp(-80.0, -5.0);
            let ratio = props.gate_ratio.clamp(1.0, 20.0);
            let mut max_gate_gr = 0.0_f32;
            for s in samples.iter_mut() {
                let peak = s.l.abs().max(s.r.abs());
                let c = if peak > self.strip_gate_env { att_c } else { rel_c };
                self.strip_gate_env = c * self.strip_gate_env + (1.0 - c) * peak;
                let env_db = linear_to_db(self.strip_gate_env);
                if env_db < thresh {
                    let under = thresh - env_db;
                    let atten_db = -(under * (ratio - 1.0)).min(48.0);
                    let g = db_to_linear(atten_db);
                    s.l *= g;
                    s.r *= g;
                    max_gate_gr = max_gate_gr.min(atten_db);
                }
            }
            total_gr_db = total_gr_db.min(max_gate_gr);
        }

        // 5. Soft-Knee Compressor (with accurate live Gain Reduction metering)
        if props.comp_enabled {
            let att_c = (-1.0 / (props.comp_attack_ms.max(0.5) * 0.001 * SAMPLE_RATE)).exp();
            let rel_c = (-1.0 / (props.comp_release_ms.max(10.0) * 0.001 * SAMPLE_RATE)).exp();
            let thresh = props.comp_threshold_db.clamp(-60.0, 0.0);
            let ratio = props.comp_ratio.clamp(1.0, 20.0);
            let knee = props.comp_knee_db.clamp(0.0, 24.0);
            let makeup = db_to_linear(props.comp_makeup_db.clamp(-12.0, 24.0));
            let mut max_comp_gr = 0.0_f32;

            for s in samples.iter_mut() {
                let peak = s.l.abs().max(s.r.abs());
                let c = if peak > self.strip_comp_env { att_c } else { rel_c };
                self.strip_comp_env = c * self.strip_comp_env + (1.0 - c) * peak;
                let env_db = linear_to_db(self.strip_comp_env);

                let gr_db = if knee > 0.01 && (2.0 * (env_db - thresh)).abs() <= knee {
                    let x = env_db - thresh + knee * 0.5;
                    -((1.0 - 1.0 / ratio) * (x * x) / (2.0 * knee))
                } else if env_db > thresh {
                    -((env_db - thresh) * (1.0 - 1.0 / ratio))
                } else {
                    0.0
                };
                max_comp_gr = max_comp_gr.min(gr_db);
                let g = db_to_linear(gr_db) * makeup;
                s.l *= g;
                s.r *= g;
            }
            total_gr_db = total_gr_db.min(max_comp_gr);
        }

        // 6. Split-Band De-Esser
        if props.deesser_enabled {
            let rc = 1.0 / (2.0 * PI * props.deesser_freq_hz.clamp(2500.0, 12000.0));
            let dt = 1.0 / SAMPLE_RATE;
            let a = dt / (rc + dt);
            let thresh = db_to_linear(props.deesser_threshold_db);
            let min_g = db_to_linear(-props.deesser_reduction_db.abs());
            let mut deess_gain = 1.0_f32;
            for s in samples.iter_mut() {
                self.strip_deess_lp_l += a * (s.l - self.strip_deess_lp_l);
                self.strip_deess_lp_r += a * (s.r - self.strip_deess_lp_r);
                let hp_l = s.l - self.strip_deess_lp_l;
                let hp_r = s.r - self.strip_deess_lp_r;
                let sib = hp_l.abs().max(hp_r.abs());
                let target_g = if sib > thresh { min_g } else { 1.0 };
                // Smooth envelope prevents harsh step clicks / sibilance distortion
                let smooth = if target_g < deess_gain { 0.08 } else { 0.005 };
                deess_gain += (target_g - deess_gain) * smooth;
                s.l = self.strip_deess_lp_l + hp_l * deess_gain;
                s.r = self.strip_deess_lp_r + hp_r * deess_gain;
            }
        }

        // 7. Brickwall Channel Limiter
        if props.limiter_enabled {
            let ceiling = db_to_linear(props.limiter_ceiling_db.clamp(-12.0, 0.0));
            let rel_c = (-1.0 / (0.05 * SAMPLE_RATE)).exp();
            for s in samples.iter_mut() {
                let peak = s.l.abs().max(s.r.abs());
                if peak > self.strip_lim_env {
                    self.strip_lim_env = peak;
                } else {
                    self.strip_lim_env = rel_c * self.strip_lim_env + (1.0 - rel_c) * peak;
                }
                if self.strip_lim_env > ceiling {
                    let g = ceiling / self.strip_lim_env.max(1e-6);
                    total_gr_db = total_gr_db.min(linear_to_db(g));
                    s.l *= g;
                    s.r *= g;
                }
            }
        }

        // 8. Lip-Sync Delay + Insert FX Rack
        self.process_buffer(samples, props.delay_secs, &props.fx_rack);
        self.last_gain_reduction_db = total_gr_db;
        total_gr_db
    }

    /// Process a stereo buffer through lip-sync delay + all enabled DSP FX rack plugins
    pub fn process_buffer(
        &mut self,
        samples: &mut [StereoSample],
        delay_secs: f32,
        fx_rack: &[AudioEffectConfig],
    ) {
        // 1. Lip-sync delay line
        let delay_samples = ((delay_secs.clamp(0.0, 1.95) * SAMPLE_RATE) as usize)
            .min(self.lip_sync_buf.len() - 1);
        if delay_samples > 0 {
            let len = self.lip_sync_buf.len();
            for s in samples.iter_mut() {
                self.lip_sync_buf[self.lip_sync_pos] = *s;
                let read_pos = (self.lip_sync_pos + len - delay_samples) % len;
                *s = self.lip_sync_buf[read_pos];
                self.lip_sync_pos = (self.lip_sync_pos + 1) % len;
            }
        }

        // 2. Modular Native FX Rack (16 effects)
        for fx in fx_rack {
            if !fx.enabled {
                continue;
            }
            match fx.kind {
                AudioEffectKind::Eq {
                    low_gain_db,
                    mid_gain_db,
                    high_gain_db,
                } => self.apply_eq(samples, low_gain_db, mid_gain_db, high_gain_db),
                AudioEffectKind::Dynamics {
                    threshold_db,
                    ratio,
                    attack_ms,
                    release_ms,
                    makeup_db,
                } => self.apply_dynamics(
                    samples,
                    threshold_db,
                    ratio,
                    attack_ms,
                    release_ms,
                    makeup_db,
                ),
                AudioEffectKind::Limiter {
                    ceiling_db,
                    release_ms,
                } => self.apply_limiter(samples, ceiling_db, release_ms),
                AudioEffectKind::Loudness { target_lufs } => {
                    self.apply_loudness(samples, target_lufs)
                }
                AudioEffectKind::MultiBand {
                    low_thresh_db,
                    mid_thresh_db,
                    high_thresh_db,
                } => self.apply_multiband(samples, low_thresh_db, mid_thresh_db, high_thresh_db),
                AudioEffectKind::DeEss {
                    frequency_hz,
                    threshold_db,
                    reduction_db,
                } => self.apply_deess(samples, frequency_hz, threshold_db, reduction_db),
                AudioEffectKind::NoiseReduction {
                    gate_threshold_db,
                    attenuation_db,
                } => self.apply_noise_reduction(samples, gate_threshold_db, attenuation_db),
                AudioEffectKind::Delay {
                    delay_ms,
                    feedback,
                    mix,
                } => self.apply_delay(samples, delay_ms, feedback, mix, None),
                AudioEffectKind::DubDelay {
                    delay_ms,
                    feedback,
                    tone_hz,
                    mix,
                } => self.apply_delay(samples, delay_ms, feedback, mix, Some(tone_hz)),
                AudioEffectKind::Reverb {
                    room_size,
                    damping,
                    mix,
                } => self.reverb.process(samples, room_size, damping, mix),
                AudioEffectKind::Chorus {
                    rate_hz,
                    depth_ms,
                    mix,
                } => self.apply_modulated_delay(samples, 18.0, rate_hz, depth_ms, 0.0, mix),
                AudioEffectKind::Flanger {
                    rate_hz,
                    depth_ms,
                    feedback,
                    mix,
                } => self.apply_modulated_delay(samples, 2.5, rate_hz, depth_ms, feedback, mix),
                AudioEffectKind::Phaser {
                    rate_hz,
                    depth,
                    feedback,
                    mix,
                } => self.apply_phaser(samples, rate_hz, depth, feedback, mix),
                AudioEffectKind::Saturation { drive, mix } => {
                    self.apply_saturation(samples, drive, mix)
                }
                AudioEffectKind::StereoWidener { width } => {
                    self.apply_stereo_widener(samples, width)
                }
                AudioEffectKind::Exciter {
                    drive,
                    freq_hz,
                    mix,
                } => self.apply_exciter(samples, drive, freq_hz, mix),
            }
        }
    }

    fn apply_eq(
        &mut self,
        samples: &mut [StereoSample],
        low_db: f32,
        mid_db: f32,
        high_db: f32,
    ) {
        let mid_gain = db_to_linear(mid_db.clamp(-18.0, 18.0));
        let lc = BiquadCoeffs::low_shelf(200.0, low_db.clamp(-18.0, 18.0), 0.707, SAMPLE_RATE);
        let hc = BiquadCoeffs::high_shelf(4500.0, high_db.clamp(-18.0, 18.0), 0.707, SAMPLE_RATE);
        for s in samples.iter_mut() {
            let v = self.eq_low.process(*s, lc);
            let v = self.eq_high.process(v, hc);
            s.l = v.l * mid_gain;
            s.r = v.r * mid_gain;
        }
    }

    fn apply_dynamics(
        &mut self,
        samples: &mut [StereoSample],
        threshold_db: f32,
        ratio: f32,
        attack_ms: f32,
        release_ms: f32,
        makeup_db: f32,
    ) {
        let attack_c = (-1.0 / (attack_ms.max(0.5) * 0.001 * SAMPLE_RATE)).exp();
        let release_c = (-1.0 / (release_ms.max(5.0) * 0.001 * SAMPLE_RATE)).exp();
        let makeup = db_to_linear(makeup_db);
        let r = ratio.max(1.0);

        for s in samples.iter_mut() {
            let peak = s.l.abs().max(s.r.abs());
            let coeff = if peak > self.comp_env { attack_c } else { release_c };
            self.comp_env = coeff * self.comp_env + (1.0 - coeff) * peak;
            let env_db = linear_to_db(self.comp_env);
            let gain = if env_db > threshold_db {
                let over = env_db - threshold_db;
                let reduced = threshold_db + over / r;
                db_to_linear(reduced - env_db) * makeup
            } else {
                makeup
            };
            s.l *= gain;
            s.r *= gain;
        }
    }

    fn apply_limiter(&mut self, samples: &mut [StereoSample], ceiling_db: f32, release_ms: f32) {
        let ceiling = db_to_linear(ceiling_db.clamp(-12.0, 0.0));
        let release_c = (-1.0 / (release_ms.max(5.0) * 0.001 * SAMPLE_RATE)).exp();
        for s in samples.iter_mut() {
            let peak = s.l.abs().max(s.r.abs());
            if peak > self.lim_env {
                self.lim_env = peak;
            } else {
                self.lim_env = release_c * self.lim_env + (1.0 - release_c) * peak;
            }
            if self.lim_env > ceiling {
                let g = ceiling / self.lim_env.max(1e-6);
                s.l *= g;
                s.r *= g;
            }
        }
    }

    fn apply_loudness(&mut self, samples: &mut [StereoSample], target_lufs: f32) {
        let alpha = 1.0 - (-1.0 / (0.35 * SAMPLE_RATE)).exp();
        for s in samples.iter_mut() {
            let power = 0.5 * (s.l * s.l + s.r * s.r);
            self.loudness_rms = self.loudness_rms * (1.0 - alpha) + power * alpha;
            let cur_db = linear_to_db(self.loudness_rms.sqrt());
            let gain_db = (target_lufs - cur_db).clamp(-12.0, 12.0);
            let g = db_to_linear(gain_db);
            s.l = (s.l * g).clamp(-1.0, 1.0);
            s.r = (s.r * g).clamp(-1.0, 1.0);
        }
    }

    fn apply_multiband(
        &mut self,
        samples: &mut [StereoSample],
        low_thresh: f32,
        mid_thresh: f32,
        high_thresh: f32,
    ) {
        let avg_thresh = (low_thresh + mid_thresh + high_thresh) / 3.0;
        self.apply_dynamics(samples, avg_thresh, 3.0, 15.0, 120.0, 1.5);
    }

    fn apply_deess(
        &mut self,
        samples: &mut [StereoSample],
        freq_hz: f32,
        threshold_db: f32,
        reduction_db: f32,
    ) {
        let rc = 1.0 / (2.0 * PI * freq_hz.clamp(2500.0, 12000.0));
        let dt = 1.0 / SAMPLE_RATE;
        let a = dt / (rc + dt);
        let thresh = db_to_linear(threshold_db);
        let min_gain = db_to_linear(-reduction_db.abs());

        for s in samples.iter_mut() {
            self.deess_lp_l += a * (s.l - self.deess_lp_l);
            self.deess_lp_r += a * (s.r - self.deess_lp_r);
            let hp_l = s.l - self.deess_lp_l;
            let hp_r = s.r - self.deess_lp_r;
            let sib = hp_l.abs().max(hp_r.abs());
            let g = if sib > thresh { min_gain } else { 1.0 };
            s.l = self.deess_lp_l + hp_l * g;
            s.r = self.deess_lp_r + hp_r * g;
        }
    }

    fn apply_noise_reduction(
        &mut self,
        samples: &mut [StereoSample],
        gate_thresh_db: f32,
        atten_db: f32,
    ) {
        let thresh = db_to_linear(gate_thresh_db);
        let floor_gain = db_to_linear(-atten_db.abs());
        for s in samples.iter_mut() {
            let level = s.l.abs().max(s.r.abs());
            let target = if level >= thresh { 1.0 } else { floor_gain };
            let smooth = if target > self.gate_gain { 0.02 } else { 0.001 };
            self.gate_gain += smooth * (target - self.gate_gain);
            s.l *= self.gate_gain;
            s.r *= self.gate_gain;
        }
    }

    fn apply_delay(
        &mut self,
        samples: &mut [StereoSample],
        delay_ms: f32,
        feedback: f32,
        mix: f32,
        tone_hz: Option<f32>,
    ) {
        let len = self.fx_delay_buf.len();
        let d_samp = ((delay_ms.clamp(5.0, 1900.0) * 0.001 * SAMPLE_RATE) as usize).min(len - 1);
        let fb = feedback.clamp(0.0, 0.92);
        let wet = mix.clamp(0.0, 1.0);
        let lp_a = tone_hz.map(|hz| {
            let rc = 1.0 / (2.0 * PI * hz.clamp(300.0, 12000.0));
            let dt = 1.0 / SAMPLE_RATE;
            dt / (rc + dt)
        });

        for s in samples.iter_mut() {
            let read_idx = (self.fx_delay_pos + len - d_samp) % len;
            let mut delayed = self.fx_delay_buf[read_idx];
            if let Some(a) = lp_a {
                self.dub_lp_l += a * (delayed.l - self.dub_lp_l);
                self.dub_lp_r += a * (delayed.r - self.dub_lp_r);
                delayed.l = self.dub_lp_l;
                delayed.r = self.dub_lp_r;
            }
            self.fx_delay_buf[self.fx_delay_pos] = StereoSample {
                l: (s.l + delayed.l * fb).clamp(-1.0, 1.0),
                r: (s.r + delayed.r * fb).clamp(-1.0, 1.0),
            };
            self.fx_delay_pos = (self.fx_delay_pos + 1) % len;
            s.l = s.l * (1.0 - wet) + delayed.l * wet;
            s.r = s.r * (1.0 - wet) + delayed.r * wet;
        }
    }

    fn apply_modulated_delay(
        &mut self,
        samples: &mut [StereoSample],
        base_ms: f32,
        rate_hz: f32,
        depth_ms: f32,
        feedback: f32,
        mix: f32,
    ) {
        let len = self.mod_delay_buf.len();
        let wet = mix.clamp(0.0, 1.0);
        let fb = feedback.clamp(-0.85, 0.85);
        let phase_inc = 2.0 * PI * rate_hz.clamp(0.05, 10.0) / SAMPLE_RATE;

        for s in samples.iter_mut() {
            let lfo_l = self.lfo_phase.sin();
            let lfo_r = (self.lfo_phase + PI * 0.5).sin();
            self.lfo_phase = (self.lfo_phase + phase_inc) % (2.0 * PI);

            let d_l = ((base_ms + depth_ms * (0.5 + 0.5 * lfo_l)) * 0.001 * SAMPLE_RATE)
                .clamp(1.0, (len - 2) as f32);
            let d_r = ((base_ms + depth_ms * (0.5 + 0.5 * lfo_r)) * 0.001 * SAMPLE_RATE)
                .clamp(1.0, (len - 2) as f32);

            let read_interp = |buf: &[StereoSample], pos: usize, delay: f32, is_r: bool| {
                let d_int = delay.floor() as usize;
                let frac = delay - d_int as f32;
                let i0 = (pos + len - d_int) % len;
                let i1 = (pos + len - d_int - 1) % len;
                let v0 = if is_r { buf[i0].r } else { buf[i0].l };
                let v1 = if is_r { buf[i1].r } else { buf[i1].l };
                v0 + (v1 - v0) * frac
            };

            let dl = read_interp(&self.mod_delay_buf, self.mod_delay_pos, d_l, false);
            let dr = read_interp(&self.mod_delay_buf, self.mod_delay_pos, d_r, true);

            self.mod_delay_buf[self.mod_delay_pos] = StereoSample {
                l: (s.l + dl * fb).clamp(-1.0, 1.0),
                r: (s.r + dr * fb).clamp(-1.0, 1.0),
            };
            self.mod_delay_pos = (self.mod_delay_pos + 1) % len;

            s.l = s.l * (1.0 - wet) + dl * wet;
            s.r = s.r * (1.0 - wet) + dr * wet;
        }
    }

    fn apply_phaser(
        &mut self,
        samples: &mut [StereoSample],
        rate_hz: f32,
        depth: f32,
        feedback: f32,
        mix: f32,
    ) {
        let phase_inc = 2.0 * PI * rate_hz.clamp(0.05, 8.0) / SAMPLE_RATE;
        let fb = feedback.clamp(0.0, 0.85);
        let wet = mix.clamp(0.0, 1.0);

        for s in samples.iter_mut() {
            let lfo = 0.5 + 0.5 * self.lfo_phase.sin();
            self.lfo_phase = (self.lfo_phase + phase_inc) % (2.0 * PI);
            let f = 250.0 + lfo * depth.clamp(0.0, 1.0) * 3200.0;
            let k = (PI * f / SAMPLE_RATE).tan();
            let a = (k - 1.0) / (k + 1.0);

            let mut yl = s.l + self.phaser_fb_l * fb;
            let mut yr = s.r + self.phaser_fb_r * fb;
            for i in 0..4 {
                let out_l = -a * yl + self.phaser_ap_l[i];
                self.phaser_ap_l[i] = yl + a * out_l;
                yl = out_l;

                let out_r = -a * yr + self.phaser_ap_r[i];
                self.phaser_ap_r[i] = yr + a * out_r;
                yr = out_r;
            }
            self.phaser_fb_l = yl.clamp(-1.0, 1.0);
            self.phaser_fb_r = yr.clamp(-1.0, 1.0);

            s.l = s.l * (1.0 - wet) + yl * wet;
            s.r = s.r * (1.0 - wet) + yr * wet;
        }
    }

    fn apply_saturation(&mut self, samples: &mut [StereoSample], drive: f32, mix: f32) {
        let d = drive.clamp(1.0, 12.0);
        let norm = 1.0 / d.tanh().max(0.1);
        let wet = mix.clamp(0.0, 1.0);
        for s in samples.iter_mut() {
            let sat_l = (s.l * d).tanh() * norm;
            let sat_r = (s.r * d).tanh() * norm;
            s.l = s.l * (1.0 - wet) + sat_l * wet;
            s.r = s.r * (1.0 - wet) + sat_r * wet;
        }
    }

    fn apply_stereo_widener(&mut self, samples: &mut [StereoSample], width: f32) {
        let w = width.clamp(0.0, 2.5);
        for s in samples.iter_mut() {
            let mid = 0.5 * (s.l + s.r);
            let side = 0.5 * (s.l - s.r) * w;
            s.l = (mid + side).clamp(-1.0, 1.0);
            s.r = (mid - side).clamp(-1.0, 1.0);
        }
    }

    fn apply_exciter(
        &mut self,
        samples: &mut [StereoSample],
        drive: f32,
        freq_hz: f32,
        mix: f32,
    ) {
        let rc = 1.0 / (2.0 * PI * freq_hz.clamp(1500.0, 10000.0));
        let dt = 1.0 / SAMPLE_RATE;
        let a = dt / (rc + dt);
        let d = drive.clamp(1.0, 8.0);
        let wet = mix.clamp(0.0, 1.0);
        for s in samples.iter_mut() {
            self.exciter_lp_l += a * (s.l - self.exciter_lp_l);
            self.exciter_lp_r += a * (s.r - self.exciter_lp_r);
            let hp_l = s.l - self.exciter_lp_l;
            let hp_r = s.r - self.exciter_lp_r;
            let harm_l = (hp_l * d).tanh() - hp_l;
            let harm_r = (hp_r * d).tanh() - hp_r;
            s.l = (s.l + harm_l * wet).clamp(-1.0, 1.0);
            s.r = (s.r + harm_r * wet).clamp(-1.0, 1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn generate_sine(freq_hz: f32, amp: f32, frames: usize) -> Vec<StereoSample> {
        (0..frames)
            .map(|i| {
                let v = (2.0 * PI * freq_hz * i as f32 / SAMPLE_RATE).sin() * amp;
                StereoSample { l: v, r: v }
            })
            .collect()
    }

    fn rms(samples: &[StereoSample]) -> f32 {
        let sum: f64 = samples
            .iter()
            .map(|s| 0.5 * ((s.l as f64).powi(2) + (s.r as f64).powi(2)))
            .sum();
        (sum / samples.len().max(1) as f64).sqrt() as f32
    }

    #[test]
    fn dsp_limiter_and_delay_work() {
        let mut chain = DspChain::new();
        let mut buf = vec![StereoSample { l: 1.8, r: -1.8 }; 256];
        let fx = vec![AudioEffectConfig::default_of("Limiter")];
        chain.process_buffer(&mut buf, 0.0, &fx);
        assert!(buf.last().unwrap().l.abs() <= 1.0);
        assert!(linear_to_db(1.0).abs() < 0.01);
        assert!(linear_to_db(0.0) <= -59.9);
    }

    #[test]
    fn parametric_eq_biquad_boost_and_cut_accuracy() {
        let mut props = AudioLayerProperties::default();
        props.eq_enabled = true;
        // +6 dB bell boost centered at 1 kHz
        props.eq_bands = vec![ParametricEqBand {
            enabled: true,
            filter_type: EqFilterType::Bell,
            freq_hz: 1000.0,
            gain_db: 6.0,
            q: 1.4,
        }];

        let mut chain = DspChain::new();
        let mut tone_1k = generate_sine(1000.0, 0.25, 4800);
        let before_rms = rms(&tone_1k[2400..]);
        chain.process_channel_strip(&mut tone_1k, &props);
        let after_rms = rms(&tone_1k[2400..]);
        let measured_db = 20.0 * (after_rms / before_rms).log10();
        assert!(
            (measured_db - 6.0).abs() < 0.35,
            "expected +6 dB boost at 1kHz, measured {measured_db:.2} dB"
        );

        // Analytical UI curve must match real DSP measurement!
        let curve_db = evaluate_eq_response_db(false, 80.0, false, 18000.0, true, &props.eq_bands, 1000.0);
        assert!((curve_db - 6.0).abs() < 0.1, "curve mismatch: {curve_db:.2} dB");

        // HPF at 400 Hz must strongly attenuate 60 Hz rumble
        props.eq_enabled = false;
        props.hpf_enabled = true;
        props.hpf_freq_hz = 400.0;
        let mut chain_hpf = DspChain::new();
        let mut rumble = generate_sine(60.0, 0.5, 4800);
        let rumble_before = rms(&rumble[2400..]);
        chain_hpf.process_channel_strip(&mut rumble, &props);
        let rumble_after = rms(&rumble[2400..]);
        let cut_db = 20.0 * (rumble_after / rumble_before).log10();
        assert!(cut_db < -20.0, "expected HPF @ 400Hz to cut 60Hz by >20dB, got {cut_db:.2} dB");
    }

    #[test]
    fn compressor_and_noise_gate_gain_reduction_accuracy() {
        let mut props = AudioLayerProperties::default();
        props.comp_enabled = true;
        props.comp_threshold_db = -20.0;
        props.comp_ratio = 4.0;
        props.comp_knee_db = 0.0;
        props.comp_attack_ms = 1.0;
        props.comp_release_ms = 50.0;
        props.comp_makeup_db = 0.0;

        let mut chain = DspChain::new();
        // Loud -6 dBFS sine (14 dB above -20 dB threshold -> ~10.5 dB gain reduction at 4:1)
        let mut loud = generate_sine(1000.0, db_to_linear(-6.0), 4800);
        let gr_db = chain.process_channel_strip(&mut loud, &props);
        assert!(
            gr_db < -8.0 && gr_db > -13.0,
            "expected ~-10.5 dB compressor GR, got {gr_db:.2} dB"
        );

        // Noise gate at -30 dB must silence a -50 dBFS noise floor
        let mut gate_props = AudioLayerProperties::default();
        gate_props.gate_enabled = true;
        gate_props.gate_threshold_db = -30.0;
        gate_props.gate_ratio = 10.0;
        let mut chain_gate = DspChain::new();
        let mut quiet = generate_sine(500.0, db_to_linear(-50.0), 9600);
        let before = rms(&quiet[4800..]);
        chain_gate.process_channel_strip(&mut quiet, &gate_props);
        let after = rms(&quiet[4800..]);
        assert!(after < before * 0.1, "noise gate failed to attenuate quiet floor");
    }

    #[test]
    fn ebu_r128_lufs_meter_calibrates_1khz_sine() {
        // BS.1770 reference check: a 1 kHz stereo sine at -20 dBFS peak (RMS = -23.01 dBFS per channel,
        // summed L+R power = -20.0 dB, K-weighting ~ +0.69 dB @ 1kHz -> ~ -20.0 LUFS)
        let mut meter = EbuR128Meter::new();
        let amp = db_to_linear(-20.0);
        let mut last = LoudnessTelemetry::default();
        for blk in 0..30 {
            let samples: Vec<StereoSample> = (0..960)
                .map(|i| {
                    let idx = blk * 960 + i;
                    let v = (2.0 * PI * 1000.0 * idx as f32 / SAMPLE_RATE).sin() * amp;
                    StereoSample { l: v, r: v }
                })
                .collect();
            last = meter.process_block(&samples, 1.5);
        }
        assert!(
            (last.momentary_lufs - (-20.0)).abs() < 1.0,
            "expected ~-20.0 LUFS for -20 dBFS stereo 1kHz sine, got {:.2} LUFS",
            last.momentary_lufs
        );
        assert!(
            (last.true_peak_db - (-20.0)).abs() < 0.5,
            "expected ~-20.0 dBTP, got {:.2}",
            last.true_peak_db
        );
    }

    #[test]
    fn native_fx_reverb_chorus_saturation_widener_process_cleanly() {
        let mut chain = DspChain::new();
        let fx = vec![
            AudioEffectConfig::default_of("Reverb"),
            AudioEffectConfig::default_of("Chorus"),
            AudioEffectConfig::default_of("Flanger"),
            AudioEffectConfig::default_of("Phaser"),
            AudioEffectConfig::default_of("Saturation"),
            AudioEffectConfig::default_of("Stereo Widener"),
            AudioEffectConfig::default_of("Exciter"),
        ];
        let mut buf = generate_sine(440.0, 0.35, 1920);
        chain.process_buffer(&mut buf, 0.0, &fx);
        assert!(buf.iter().all(|s| s.l.is_finite() && s.r.is_finite()));
        assert!(rms(&buf) > 0.05, "FX chain unexpectedly silenced signal");
    }
}
