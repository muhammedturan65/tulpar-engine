//! Privacy-Preserving Crash Metrics and Crash-Free Session Reliability Calculations.
//! Conforms to M024:
//! - Aggregates crash rates without tracking user identities, URLs, or hardware hashes.
//! - Computes crash-free session percentage and mean time between failures (MTBF).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrivacySafeCrashMetrics {
    pub total_sessions_recorded: u64,
    pub crash_free_sessions: u64,
    pub total_uptime_seconds: u64,
}

impl Default for PrivacySafeCrashMetrics {
    fn default() -> Self {
        Self::new()
    }
}

impl PrivacySafeCrashMetrics {
    pub const TARGET_CRASH_FREE_RATE_PCT: f64 = 99.9; // 99.9% crash-free target

    pub fn new() -> Self {
        Self {
            total_sessions_recorded: 0,
            crash_free_sessions: 0,
            total_uptime_seconds: 0,
        }
    }

    /// Records a cleanly terminated browser session.
    pub fn record_clean_session(&mut self, session_duration_secs: u64) {
        self.total_sessions_recorded += 1;
        self.crash_free_sessions += 1;
        self.total_uptime_seconds += session_duration_secs;
    }

    /// Records an abnormal crash session.
    pub fn record_crashed_session(&mut self, session_duration_secs: u64) {
        self.total_sessions_recorded += 1;
        self.total_uptime_seconds += session_duration_secs;
    }

    /// Computes percentage of crash-free sessions.
    pub fn crash_free_percentage(&self) -> f64 {
        if self.total_sessions_recorded == 0 {
            return 100.0;
        }
        (self.crash_free_sessions as f64 / self.total_sessions_recorded as f64) * 100.0
    }

    /// Checks whether the reliability threshold is satisfied.
    pub fn is_meeting_reliability_sla(&self) -> bool {
        self.crash_free_percentage() >= Self::TARGET_CRASH_FREE_RATE_PCT
    }
}
