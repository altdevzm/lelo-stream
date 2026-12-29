use parking_lot::Mutex;
use std::collections::HashMap;

/// Bounded reusable RGBA frame buffer pool (`wc-media/src/pool.rs`).
/// Eliminates repeated multi-megabyte heap allocations at 30–60 fps while capping pooled memory.
pub struct FramePool {
    max_per_size: usize,
    buckets: Mutex<HashMap<usize, Vec<Vec<u8>>>>,
}

impl Default for FramePool {
    fn default() -> Self {
        Self::new(12)
    }
}

impl FramePool {
    pub fn new(max_per_size: usize) -> Self {
        Self {
            max_per_size: max_per_size.max(1),
            buckets: Mutex::new(HashMap::new()),
        }
    }

    /// Acquire a zero-churn buffer of exact length `byte_len` (reuses pooled allocation when available).
    pub fn acquire(&self, byte_len: usize) -> Vec<u8> {
        if let Some(list) = self.buckets.lock().get_mut(&byte_len) {
            if let Some(buf) = list.pop() {
                return buf;
            }
        }
        vec![0u8; byte_len]
    }

    /// Return a finished RGBA buffer to the pool; drops excess slabs to keep RAM bounded.
    pub fn release(&self, buf: Vec<u8>) {
        let len = buf.len();
        if len == 0 {
            return;
        }
        let mut map = self.buckets.lock();
        let entry = map.entry(len).or_default();
        if entry.len() < self.max_per_size {
            entry.push(buf);
        }
    }

    pub fn pooled_buffer_count(&self) -> usize {
        self.buckets.lock().values().map(|v| v.len()).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_pool_reuses_buffers_and_bounds_memory() {
        let pool = FramePool::new(3);
        let b1 = pool.acquire(1024);
        let ptr1 = b1.as_ptr();
        pool.release(b1);
        assert_eq!(pool.pooled_buffer_count(), 1);

        let b2 = pool.acquire(1024);
        assert_eq!(b2.as_ptr(), ptr1, "expected exact buffer pointer reuse");

        // Cap enforcement: releasing 6 buffers into a max_per_size=3 pool retains at most 3
        for _ in 0..6 {
            pool.release(vec![0u8; 1024]);
        }
        assert_eq!(pool.pooled_buffer_count(), 3);
    }
}
