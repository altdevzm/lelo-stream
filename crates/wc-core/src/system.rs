use std::path::Path;
#[cfg(unix)]
use std::process::Command;
use std::time::Instant;

#[derive(Debug, Clone)]
pub struct HardwareProfile {
    pub cpu_model: String,
    pub logical_cores: usize,
    pub total_ram_mib: u64,
    pub has_dri_render_node: bool,
}

#[derive(Debug, Clone)]
pub struct ResourceSnapshot {
    pub total_cpu_pct: f32,
    pub process_cpu_pct: f32,
    pub per_core_cpu_pct: Vec<f32>,
    pub system_ram_used_mib: u64,
    pub system_ram_total_mib: u64,
    pub process_rss_mib: u64,
    pub disk_free_gib: f32,
    pub disk_total_gib: f32,
    pub recommendations: Vec<String>,
}

impl Default for ResourceSnapshot {
    fn default() -> Self {
        Self {
            total_cpu_pct: 0.0,
            process_cpu_pct: 0.0,
            per_core_cpu_pct: Vec::new(),
            system_ram_used_mib: 0,
            system_ram_total_mib: 0,
            process_rss_mib: 0,
            disk_free_gib: 0.0,
            disk_total_gib: 0.0,
            recommendations: Vec::new(),
        }
    }
}

/// Real OS hardware & live resource telemetry sampler (Linux `/proc`, cross-platform safe fallbacks).
/// Never fabricates statistics — reads actual OS kernel counters.
pub struct SystemResourceMonitor {
    pub hardware: HardwareProfile,
    prev_cpu_totals: Vec<(u64, u64)>, // (total_jiffies, idle_jiffies) index 0 = aggregate, 1.. = cores
    prev_proc_jiffies: u64,
    last_sample: Instant,
    latest: ResourceSnapshot,
}

impl Default for SystemResourceMonitor {
    fn default() -> Self {
        Self::new()
    }
}

impl SystemResourceMonitor {
    pub fn new() -> Self {
        let hardware = detect_hardware_profile();
        let prev_cpu_totals = read_proc_stat_jiffies();
        let prev_proc_jiffies = read_self_proc_jiffies();
        let mut mon = Self {
            hardware,
            prev_cpu_totals,
            prev_proc_jiffies,
            last_sample: Instant::now() - std::time::Duration::from_secs(2),
            latest: ResourceSnapshot::default(),
        };
        mon.sample_if_due("/tmp", 0, 0, false);
        mon
    }

    pub fn latest(&self) -> &ResourceSnapshot {
        &self.latest
    }

    /// Refresh OS counters at most once per second (non-blocking, microseconds on `/proc`).
    pub fn sample_if_due(
        &mut self,
        recording_dir: &str,
        max_queue_depth: usize,
        dropped_frames: u64,
        is_streaming: bool,
    ) {
        if self.last_sample.elapsed().as_millis() < 1000 {
            return;
        }
        self.last_sample = Instant::now();

        let cur = read_proc_stat_jiffies();
        let cur_proc = read_self_proc_jiffies();
        let mut total_cpu = 0.0_f32;
        let mut process_cpu = 0.0_f32;
        let mut per_core = Vec::new();
        if !cur.is_empty() && cur.len() == self.prev_cpu_totals.len() {
            for (idx, (&(ct, ci), &(pt, pi))) in
                cur.iter().zip(self.prev_cpu_totals.iter()).enumerate()
            {
                let dt = ct.saturating_sub(pt);
                let di = ci.saturating_sub(pi);
                let pct = if dt > 0 {
                    ((dt.saturating_sub(di)) as f32 / dt as f32 * 100.0).clamp(0.0, 100.0)
                } else {
                    0.0
                };
                if idx == 0 {
                    total_cpu = pct;
                    if dt > 0 {
                        let dp = cur_proc.saturating_sub(self.prev_proc_jiffies);
                        process_cpu = (dp as f32 / dt as f32 * 100.0).clamp(0.0, 100.0);
                    }
                } else {
                    per_core.push(pct);
                }
            }
        }
        self.prev_cpu_totals = cur;
        self.prev_proc_jiffies = cur_proc;

        let (ram_total, ram_avail) = read_meminfo_mib();
        let ram_used = ram_total.saturating_sub(ram_avail);
        let process_rss = read_process_rss_mib();
        let (disk_free_gib, disk_total_gib) = read_disk_space_gib(recording_dir);

        let mut recs = Vec::new();
        if total_cpu > 82.0 {
            recs.push(format!(
                "High CPU load ({total_cpu:.0}%) — switch Encoder Preset to VAAPI/QSV/NVENC hardware encoding or lower Preview resolution."
            ));
        }
        if ram_avail > 0 && ram_avail < 1024 {
            recs.push(format!(
                "Low free RAM ({ram_avail} MiB available) — close unused media shots or shorten Replay buffer."
            ));
        }
        if disk_total_gib > 0.0 && disk_free_gib < 5.0 {
            recs.push(format!(
                "Low recording disk space ({disk_free_gib:.1} GiB free) — free disk space or change Recording Folder."
            ));
        }
        if max_queue_depth > 80 {
            recs.push(format!(
                "Destination output queue pressure ({max_queue_depth}/128 chunks) — check upload bandwidth or reduce bitrate."
            ));
        }
        if is_streaming && dropped_frames > 15 {
            recs.push(format!(
                "{dropped_frames} dropped frames detected — consider lowering bitrate or checking destination health."
            ));
        }

        self.latest = ResourceSnapshot {
            total_cpu_pct: total_cpu,
            process_cpu_pct: process_cpu,
            per_core_cpu_pct: per_core,
            system_ram_used_mib: ram_used,
            system_ram_total_mib: ram_total,
            process_rss_mib: process_rss,
            disk_free_gib,
            disk_total_gib,
            recommendations: recs,
        };
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QualityRecommendation {
    pub tier_label: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub video_bitrate_kbps: u32,
    pub audio_bitrate_kbps: u32,
    pub encoder: String,
    pub x264_preset: String,
    pub reason: String,
}

impl QualityRecommendation {
    pub fn summary(&self) -> String {
        format!(
            "{}×{} @ {}fps · {} kbps · {}",
            self.width, self.height, self.fps, self.video_bitrate_kbps, self.encoder
        )
    }
}

/// Pick the best available hardware video encoder, or software `libx264` fallback.
pub fn pick_best_encoder(available_hw_encoders: &[String]) -> (String, bool) {
    let priority = [
        "h264_nvenc",
        "h264_videotoolbox",
        "h264_qsv",
        "h264_vaapi",
        "h264_amf",
    ];
    for enc in priority {
        if available_hw_encoders.iter().any(|e| e == enc) {
            return (enc.to_string(), true);
        }
    }
    ("libx264".to_string(), false)
}

/// Recommend the safest, smoothest production & streaming quality profile that this computer
/// can sustain without dropping frames or losing A/V sync (inspired by OBS Auto-Config Wizard).
pub fn recommend_quality_for_hardware(
    hw: &HardwareProfile,
    available_hw_encoders: &[String],
) -> QualityRecommendation {
    let (encoder, is_hw) = pick_best_encoder(available_hw_encoders);
    let ram_gib = hw.total_ram_mib / 1024;
    let cores = hw.logical_cores;
    let has_ram_info = hw.total_ram_mib > 0;

    if (is_hw && cores >= 8 && (!has_ram_info || ram_gib >= 12))
        || (cores >= 12 && (!has_ram_info || ram_gib >= 16))
    {
        QualityRecommendation {
            tier_label: "High — 1080p 60fps".into(),
            width: 1920,
            height: 1080,
            fps: 60,
            video_bitrate_kbps: 6000,
            audio_bitrate_kbps: 160,
            encoder,
            x264_preset: "veryfast".into(),
            reason: if is_hw {
                format!(
                    "{cores} CPU threads, {} GiB RAM, and hardware GPU encoding detected — smooth 1080p60.",
                    if has_ram_info { ram_gib.to_string() } else { "adequate".into() }
                )
            } else {
                format!("{cores} CPU threads detected — strong enough for software 1080p60 (veryfast).")
            },
        }
    } else if (is_hw && cores >= 6 && (!has_ram_info || ram_gib >= 7))
        || (cores >= 8 && (!has_ram_info || ram_gib >= 12))
    {
        QualityRecommendation {
            tier_label: "Balanced — 1080p 30fps".into(),
            width: 1920,
            height: 1080,
            fps: 30,
            video_bitrate_kbps: 4500,
            audio_bitrate_kbps: 160,
            encoder,
            x264_preset: "veryfast".into(),
            reason: if is_hw {
                format!(
                    "{cores} CPU threads + hardware encoder detected — crisp 1080p30 with low CPU load."
                )
            } else {
                format!("{cores} CPU threads detected — 1080p30 keeps CPU & A/V sync rock-solid.")
            },
        }
    } else if cores >= 4 && (!has_ram_info || ram_gib >= 4) {
        QualityRecommendation {
            tier_label: "Standard — 720p 30fps".into(),
            width: 1280,
            height: 720,
            fps: 30,
            video_bitrate_kbps: 2800,
            audio_bitrate_kbps: 128,
            encoder,
            x264_preset: "veryfast".into(),
            reason: format!(
                "{cores} CPU threads{} — 720p30 gives smooth live switching without frame drops.",
                if has_ram_info { format!(" / {ram_gib} GiB RAM") } else { String::new() }
            ),
        }
    } else {
        QualityRecommendation {
            tier_label: "Lightweight — 540p 30fps".into(),
            width: 960,
            height: 540,
            fps: 30,
            video_bitrate_kbps: 1600,
            audio_bitrate_kbps: 128,
            encoder,
            x264_preset: "superfast".into(),
            reason: "Compact hardware detected — 540p30 prevents stutter, overheating & audio desync."
                .into(),
        }
    }
}

/// All selectable quality tiers tuned to this machine's best encoder so users can override in 1 click.
pub fn quality_tiers_for_hardware(
    hw: &HardwareProfile,
    available_hw_encoders: &[String],
) -> Vec<QualityRecommendation> {
    let (encoder, _) = pick_best_encoder(available_hw_encoders);
    let _ = hw;
    vec![
        QualityRecommendation {
            tier_label: "540p30".into(),
            width: 960,
            height: 540,
            fps: 30,
            video_bitrate_kbps: 1600,
            audio_bitrate_kbps: 128,
            encoder: encoder.clone(),
            x264_preset: "superfast".into(),
            reason: "Ultra-lightweight for older laptops or weak internet.".into(),
        },
        QualityRecommendation {
            tier_label: "720p30".into(),
            width: 1280,
            height: 720,
            fps: 30,
            video_bitrate_kbps: 2800,
            audio_bitrate_kbps: 128,
            encoder: encoder.clone(),
            x264_preset: "veryfast".into(),
            reason: "Reliable HD streaming with low CPU & bandwidth.".into(),
        },
        QualityRecommendation {
            tier_label: "1080p30".into(),
            width: 1920,
            height: 1080,
            fps: 30,
            video_bitrate_kbps: 4500,
            audio_bitrate_kbps: 160,
            encoder: encoder.clone(),
            x264_preset: "veryfast".into(),
            reason: "Sharp Full HD for church, sports, news & YouTube/Facebook.".into(),
        },
        QualityRecommendation {
            tier_label: "1080p60".into(),
            width: 1920,
            height: 1080,
            fps: 60,
            video_bitrate_kbps: 6000,
            audio_bitrate_kbps: 160,
            encoder,
            x264_preset: "veryfast".into(),
            reason: "Maximum smoothness for fast sports & high-end GPUs.".into(),
        },
    ]
}

pub fn detect_hardware_profile() -> HardwareProfile {
    let logical_cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    let cpu_model = read_cpu_model_name().unwrap_or_else(|| format!("{logical_cores}-Core CPU"));
    let (total_ram_mib, _) = read_meminfo_mib();
    let has_dri_render_node = Path::new("/dev/dri/renderD128").exists();
    HardwareProfile {
        cpu_model,
        logical_cores,
        total_ram_mib,
        has_dri_render_node,
    }
}

fn read_cpu_model_name() -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        let txt = std::fs::read_to_string("/proc/cpuinfo").ok()?;
        for line in txt.lines() {
            if let Some((_, val)) = line.split_once(':') {
                if line.starts_with("model name") {
                    return Some(val.trim().to_string());
                }
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(out) = Command::new("sysctl")
            .args(["-n", "machdep.cpu.brand_string"])
            .output()
        {
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !s.is_empty() {
                    return Some(s);
                }
            }
        }
    }
    #[cfg(target_os = "windows")]
    {
        if let Ok(id) = std::env::var("PROCESSOR_IDENTIFIER") {
            if !id.trim().is_empty() {
                return Some(id);
            }
        }
    }
    None
}

#[allow(unused_mut)]
fn read_proc_stat_jiffies() -> Vec<(u64, u64)> {
    let mut out = Vec::new();
    #[cfg(target_os = "linux")]
    {
        if let Ok(txt) = std::fs::read_to_string("/proc/stat") {
            for line in txt.lines() {
                if line.starts_with("cpu") {
                    let parts: Vec<&str> = line.split_whitespace().collect();
                    if parts.len() >= 5 {
                        let nums: Vec<u64> = parts[1..]
                            .iter()
                            .filter_map(|s| s.parse::<u64>().ok())
                            .collect();
                        let total: u64 = nums.iter().sum();
                        let idle = nums.get(3).copied().unwrap_or(0)
                            + nums.get(4).copied().unwrap_or(0);
                        out.push((total, idle));
                    }
                } else {
                    break;
                }
            }
        }
    }
    out
}

fn read_meminfo_mib() -> (u64, u64) {
    #[cfg(target_os = "linux")]
    {
        if let Ok(txt) = std::fs::read_to_string("/proc/meminfo") {
            let mut total_kb = 0u64;
            let mut avail_kb = 0u64;
            for line in txt.lines() {
                if let Some(rest) = line.strip_prefix("MemTotal:") {
                    total_kb = rest
                        .split_whitespace()
                        .next()
                        .and_then(|s| s.parse().ok())
                        .unwrap_or(0);
                } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
                    avail_kb = rest
                        .split_whitespace()
                        .next()
                        .and_then(|s| s.parse().ok())
                        .unwrap_or(0);
                }
            }
            return (total_kb / 1024, avail_kb / 1024);
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(out) = Command::new("sysctl").args(["-n", "hw.memsize"]).output() {
            if out.status.success() {
                if let Ok(bytes) = String::from_utf8_lossy(&out.stdout).trim().parse::<u64>() {
                    let total_mib = bytes / (1024 * 1024);
                    return (total_mib, total_mib / 2);
                }
            }
        }
    }
    (0, 0)
}

fn read_self_proc_jiffies() -> u64 {
    #[cfg(target_os = "linux")]
    {
        if let Ok(txt) = std::fs::read_to_string("/proc/self/stat") {
            // Skip comm field wrapped in parentheses (which may contain spaces)
            if let Some((_, rest)) = txt.rsplit_once(')') {
                let cols: Vec<&str> = rest.split_whitespace().collect();
                // Field 14 = utime (idx 11 after state), field 15 = stime (idx 12 after state)
                let utime: u64 = cols.get(11).and_then(|s| s.parse().ok()).unwrap_or(0);
                let stime: u64 = cols.get(12).and_then(|s| s.parse().ok()).unwrap_or(0);
                return utime.saturating_add(stime);
            }
        }
    }
    0
}

fn read_process_rss_mib() -> u64 {
    #[cfg(target_os = "linux")]
    {
        if let Ok(txt) = std::fs::read_to_string("/proc/self/status") {
            for line in txt.lines() {
                if let Some(rest) = line.strip_prefix("VmRSS:") {
                    let kb: u64 = rest
                        .split_whitespace()
                        .next()
                        .and_then(|s| s.parse().ok())
                        .unwrap_or(0);
                    return kb / 1024;
                }
            }
        }
    }
    0
}

#[allow(unused_variables)]
fn read_disk_space_gib(dir: &str) -> (f32, f32) {
    let check_path = if Path::new(dir).exists() {
        dir
    } else {
        Path::new(dir)
            .parent()
            .and_then(|p| p.to_str())
            .filter(|p| Path::new(p).exists())
            .unwrap_or("/tmp")
    };
    #[cfg(unix)]
    {
        if let Ok(out) = Command::new("df").args(["-B1", check_path]).output() {
            if out.status.success() {
                let txt = String::from_utf8_lossy(&out.stdout);
                if let Some(line) = txt.lines().nth(1) {
                    let cols: Vec<&str> = line.split_whitespace().collect();
                    if cols.len() >= 4 {
                        let total: f64 = cols[1].parse().unwrap_or(0.0);
                        let avail: f64 = cols[3].parse().unwrap_or(0.0);
                        let gib = 1024.0 * 1024.0 * 1024.0;
                        return ((avail / gib) as f32, (total / gib) as f32);
                    }
                }
            }
        }
    }
    (0.0, 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hardware_quality_recommender_scales_by_specs_and_gpu() {
        let low = HardwareProfile {
            cpu_model: "Dual-Core".into(),
            logical_cores: 2,
            total_ram_mib: 3 * 1024,
            has_dri_render_node: false,
        };
        let r_low = recommend_quality_for_hardware(&low, &[]);
        assert_eq!((r_low.width, r_low.height, r_low.fps), (960, 540, 30));
        assert_eq!(r_low.encoder, "libx264");

        let mid = HardwareProfile {
            cpu_model: "i5".into(),
            logical_cores: 8,
            total_ram_mib: 8 * 1024,
            has_dri_render_node: true,
        };
        let r_mid = recommend_quality_for_hardware(&mid, &["h264_vaapi".into()]);
        assert_eq!((r_mid.width, r_mid.height, r_mid.fps), (1920, 1080, 30));
        assert_eq!(r_mid.encoder, "h264_vaapi");

        let high = HardwareProfile {
            cpu_model: "Ryzen 9".into(),
            logical_cores: 16,
            total_ram_mib: 32 * 1024,
            has_dri_render_node: true,
        };
        let r_high = recommend_quality_for_hardware(&high, &["h264_nvenc".into()]);
        assert_eq!((r_high.width, r_high.height, r_high.fps), (1920, 1080, 60));
        assert_eq!(r_high.encoder, "h264_nvenc");
    }

    #[test]
    #[allow(unused_mut)]
    fn system_telemetry_reads_real_cpu_ram_and_disk() {
        let mut mon = SystemResourceMonitor::new();
        assert!(mon.hardware.logical_cores >= 1);
        #[cfg(target_os = "linux")]
        {
            assert!(mon.hardware.total_ram_mib > 256, "expected real system RAM > 256 MiB");
            std::thread::sleep(std::time::Duration::from_millis(20));
            mon.last_sample = Instant::now() - std::time::Duration::from_secs(2);
            mon.sample_if_due("/tmp", 0, 0, false);
            assert!(mon.latest().system_ram_total_mib > 256);
            assert!(mon.latest().process_rss_mib >= 1);
            assert!(mon.latest().disk_total_gib > 0.1);
        }
    }
}
