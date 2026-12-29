use std::sync::Arc;
use std::time::Instant;

#[derive(Debug, Clone)]
pub struct VideoFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Arc<Vec<u8>>,
    pub pts_secs: f64,
    pub captured_at: Instant,
    pub sequence: u64,
}

impl VideoFrame {
    pub fn solid(width: u32, height: u32, rgba_pixel: [u8; 4]) -> Self {
        let count = (width * height) as usize;
        let mut buf = Vec::with_capacity(count * 4);
        for _ in 0..count {
            buf.extend_from_slice(&rgba_pixel);
        }
        Self {
            width,
            height,
            rgba: Arc::new(buf),
            pts_secs: 0.0,
            captured_at: Instant::now(),
            sequence: 0,
        }
    }
}

#[derive(Debug, Clone)]
pub enum SourceStatus {
    Connecting,
    Live { fps: f32, width: u32, height: u32 },
    Paused,
    Reconnecting { attempt: u32, last_error: String },
    Error(String),
    Idle,
}
