//! Audio/Video Clock Synchronization and Presentation Timestamp (PTS) Pacing.
//! Conforms to WHATWG media playback synchronization standards in 100% Safe Rust.

/// Action decision for pacing video frame rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncAction {
    /// Video frame is within synchronization threshold (present immediately).
    Present,
    /// Video frame is behind audio master clock (drop frame to catch up).
    Drop,
    /// Video frame is ahead of audio master clock (wait/hold current frame).
    Wait,
}

/// A/V Synchronization Engine tracking audio master clock and pacing video PTS.
#[derive(Debug, Clone)]
pub struct AudioVideoSyncEngine {
    audio_clock_secs: f64,
    sync_threshold_secs: f64,
    total_frames_presented: usize,
    total_frames_dropped: usize,
    total_frames_waited: usize,
    max_drift_secs: f64,
}

impl Default for AudioVideoSyncEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl AudioVideoSyncEngine {
    /// Creates a sync engine with default 20ms (0.020s) drift tolerance.
    pub fn new() -> Self {
        Self {
            audio_clock_secs: 0.0,
            sync_threshold_secs: 0.020, // 20 ms acceptable sync window
            total_frames_presented: 0,
            total_frames_dropped: 0,
            total_frames_waited: 0,
            max_drift_secs: 0.0,
        }
    }

    pub fn with_threshold(mut self, threshold_secs: f64) -> Self {
        self.sync_threshold_secs = threshold_secs.max(0.005);
        self
    }

    pub fn audio_clock(&self) -> f64 {
        self.audio_clock_secs
    }

    pub fn set_audio_clock(&mut self, time_secs: f64) {
        if time_secs >= 0.0 {
            self.audio_clock_secs = time_secs;
        }
    }

    pub fn advance_audio_clock(&mut self, delta_secs: f64) {
        if delta_secs > 0.0 {
            self.audio_clock_secs += delta_secs;
        }
    }

    /// Evaluates a video frame's PTS against audio master clock.
    pub fn evaluate_video_pts(&mut self, video_pts_secs: f64) -> SyncAction {
        let drift = video_pts_secs - self.audio_clock_secs;
        let abs_drift = drift.abs();

        if abs_drift > self.max_drift_secs {
            self.max_drift_secs = abs_drift;
        }

        if abs_drift <= self.sync_threshold_secs {
            self.total_frames_presented += 1;
            SyncAction::Present
        } else if drift < -self.sync_threshold_secs {
            // Video is behind audio by more than 20ms -> Drop frame to catch up
            self.total_frames_dropped += 1;
            SyncAction::Drop
        } else {
            // Video is ahead of audio by more than 20ms -> Hold frame
            self.total_frames_waited += 1;
            SyncAction::Wait
        }
    }

    pub fn total_frames_presented(&self) -> usize {
        self.total_frames_presented
    }

    pub fn total_frames_dropped(&self) -> usize {
        self.total_frames_dropped
    }

    pub fn total_frames_waited(&self) -> usize {
        self.total_frames_waited
    }

    pub fn max_drift_secs(&self) -> f64 {
        self.max_drift_secs
    }

    pub fn reset_stats(&mut self) {
        self.total_frames_presented = 0;
        self.total_frames_dropped = 0;
        self.total_frames_waited = 0;
        self.max_drift_secs = 0.0;
    }
}
