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
        let mut mon = Self {
            hardware,
            prev_cpu_totals,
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
        let mut total_cpu = 0.0_f32;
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
                } else {
                    per_core.push(pct);
                }
            }
        }
        self.prev_cpu_totals = cur;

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
    (0, 0)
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
