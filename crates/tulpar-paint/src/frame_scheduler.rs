//! Frame Scheduler, Vsync Pacing, and Performance Telemetry (M014).
//!
//! Complies with M014: Enforces frame pacing against the 16.67 ms (60 FPS) budget,
//! detects jank and dropped frames, and computes p50/p95/p99 frame duration metrics.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// Present mode for GPU compositing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresentMode {
    /// FIFO / VSync enabled (tearing-free, locked to display refresh rate).
    Fifo,
    /// Mailbox (low-latency non-blocking triple buffering).
    Mailbox,
    /// Immediate (no sync, renders as fast as possible, may tear).
    Immediate,
}

/// Real-time frame pacing statistics and percentiles.
#[derive(Debug, Clone, PartialEq)]
pub struct FramePacingMetrics {
    pub total_frames: u64,
    pub dropped_frames: u64,
    pub jank_frames: u64,
    pub avg_frame_time_us: f64,
    pub min_frame_time_us: u64,
    pub max_frame_time_us: u64,
    pub p50_frame_time_us: u64,
    pub p95_frame_time_us: u64,
    pub p99_frame_time_us: u64,
    pub current_fps: f64,
}

/// Frame scheduler and telemetry monitor.
#[derive(Debug, Clone)]
pub struct FrameScheduler {
    target_fps: u32,
    frame_budget: Duration,
    present_mode: PresentMode,
    frame_history: VecDeque<Duration>,
    max_history_len: usize,
    current_frame_start: Option<Instant>,
    total_frames_rendered: u64,
    total_dropped_frames: u64,
    total_jank_frames: u64,
}

impl Default for FrameScheduler {
    fn default() -> Self {
        Self::new(60, PresentMode::Fifo)
    }
}

impl FrameScheduler {
    /// Creates a frame scheduler configured for target refresh rate (e.g. 60 Hz or 120 Hz).
    pub fn new(target_fps: u32, present_mode: PresentMode) -> Self {
        let fps = target_fps.max(1);
        let budget_us = 1_000_000 / fps as u64;
        Self {
            target_fps: fps,
            frame_budget: Duration::from_micros(budget_us),
            present_mode,
            frame_history: VecDeque::with_capacity(300),
            max_history_len: 300,
            current_frame_start: None,
            total_frames_rendered: 0,
            total_dropped_frames: 0,
            total_jank_frames: 0,
        }
    }

    /// Marks the start of a new rendering frame pass.
    pub fn begin_frame(&mut self) {
        self.current_frame_start = Some(Instant::now());
    }

    /// Records the completion of a rendering frame and updates pacing telemetry.
    pub fn end_frame(&mut self) -> Duration {
        let duration = match self.current_frame_start.take() {
            Some(start) => start.elapsed(),
            None => Duration::from_micros(0),
        };

        self.record_frame_duration(duration);
        duration
    }

    /// Manually records a measured frame duration (useful for deterministic tests).
    pub fn record_frame_duration(&mut self, duration: Duration) {
        self.total_frames_rendered += 1;

        if duration > self.frame_budget {
            self.total_dropped_frames += 1;
        }

        // Jank: frame took more than 1.5x target budget
        let jank_threshold = self.frame_budget + (self.frame_budget / 2);
        if duration > jank_threshold {
            self.total_jank_frames += 1;
        }

        if self.frame_history.len() >= self.max_history_len {
            self.frame_history.pop_front();
        }
        self.frame_history.push_back(duration);
    }

    /// Calculates current frame metrics including p50, p95, and p99 percentiles.
    pub fn metrics(&self) -> FramePacingMetrics {
        if self.frame_history.is_empty() {
            return FramePacingMetrics {
                total_frames: self.total_frames_rendered,
                dropped_frames: self.total_dropped_frames,
                jank_frames: self.total_jank_frames,
                avg_frame_time_us: 0.0,
                min_frame_time_us: 0,
                max_frame_time_us: 0,
                p50_frame_time_us: 0,
                p95_frame_time_us: 0,
                p99_frame_time_us: 0,
                current_fps: 0.0,
            };
        }

        let mut sorted_us: Vec<u64> = self
            .frame_history
            .iter()
            .map(|d| d.as_micros() as u64)
            .collect();
        sorted_us.sort_unstable();

        let count = sorted_us.len();
        let sum_us: u64 = sorted_us.iter().sum();
        let avg_us = sum_us as f64 / count as f64;

        let min_us = *sorted_us.first().unwrap_or(&0);
        let max_us = *sorted_us.last().unwrap_or(&0);

        let p50_idx = ((count as f64 * 0.50).round() as usize).min(count - 1);
        let p95_idx = ((count as f64 * 0.95).round() as usize).min(count - 1);
        let p99_idx = ((count as f64 * 0.99).round() as usize).min(count - 1);

        let p50_us = sorted_us[p50_idx];
        let p95_us = sorted_us[p95_idx];
        let p99_us = sorted_us[p99_idx];

        let current_fps = if avg_us > 0.0 {
            1_000_000.0 / avg_us
        } else {
            0.0
        };

        FramePacingMetrics {
            total_frames: self.total_frames_rendered,
            dropped_frames: self.total_dropped_frames,
            jank_frames: self.total_jank_frames,
            avg_frame_time_us: avg_us,
            min_frame_time_us: min_us,
            max_frame_time_us: max_us,
            p50_frame_time_us: p50_us,
            p95_frame_time_us: p95_us,
            p99_frame_time_us: p99_us,
            current_fps,
        }
    }

    pub fn frame_budget(&self) -> Duration {
        self.frame_budget
    }

    pub fn present_mode(&self) -> PresentMode {
        self.present_mode
    }

    pub fn target_fps(&self) -> u32 {
        self.target_fps
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_frame_scheduler_pacing_and_percentiles() {
        let mut scheduler = FrameScheduler::new(60, PresentMode::Fifo);
        assert_eq!(scheduler.frame_budget(), Duration::from_micros(16_666));

        // Record 100 frames with controlled latencies:
        // 90 frames at 8ms (smooth)
        for _ in 0..90 {
            scheduler.record_frame_duration(Duration::from_millis(8));
        }
        // 8 frames at 18ms (dropped frame)
        for _ in 0..8 {
            scheduler.record_frame_duration(Duration::from_millis(18));
        }
        // 2 frames at 30ms (severe jank > 25ms)
        for _ in 0..2 {
            scheduler.record_frame_duration(Duration::from_millis(30));
        }

        let metrics = scheduler.metrics();
        assert_eq!(metrics.total_frames, 100);
        assert_eq!(metrics.dropped_frames, 10); // 8 + 2
        assert_eq!(metrics.jank_frames, 2);

        // p50 should be ~8000 µs
        assert_eq!(metrics.p50_frame_time_us, 8000);
        // p95 should be ~18000 µs
        assert_eq!(metrics.p95_frame_time_us, 18000);
        // p99 should be ~30000 µs
        assert_eq!(metrics.p99_frame_time_us, 30000);
    }
}
