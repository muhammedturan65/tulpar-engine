//! Hung Renderer Process Watchdog and Automated Recovery.
//! Conforms to M024:
//! - Tracks process heartbeat pings to detect frozen/infinite-loop renderer processes.
//! - Prevents main browser UI thread deadlocks with automated recovery.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProcessHealthState {
    Healthy,
    Degraded,
    Hung,
    Terminated,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessHeartbeatEntry {
    pub pid: u32,
    pub last_heartbeat_timestamp_secs: u64,
    pub health_state: ProcessHealthState,
    pub consecutive_timeouts: u32,
}

pub struct HungRendererWatchdog {
    pub hung_timeout_secs: u64,
    processes: HashMap<u32, ProcessHeartbeatEntry>,
}

impl Default for HungRendererWatchdog {
    fn default() -> Self {
        Self::new(15) // 15-second hung timeout threshold
    }
}

impl HungRendererWatchdog {
    pub fn new(hung_timeout_secs: u64) -> Self {
        Self {
            hung_timeout_secs,
            processes: HashMap::new(),
        }
    }

    /// Registers or updates a heartbeat for a renderer process.
    pub fn record_heartbeat(&mut self, pid: u32, timestamp_secs: u64) {
        let entry = self.processes.entry(pid).or_insert(ProcessHeartbeatEntry {
            pid,
            last_heartbeat_timestamp_secs: timestamp_secs,
            health_state: ProcessHealthState::Healthy,
            consecutive_timeouts: 0,
        });
        entry.last_heartbeat_timestamp_secs = timestamp_secs;
        entry.health_state = ProcessHealthState::Healthy;
        entry.consecutive_timeouts = 0;
    }

    /// Checks all monitored processes against the current timestamp, identifying hung renderers.
    pub fn check_health(&mut self, current_time_secs: u64) -> Vec<u32> {
        let mut hung_pids = Vec::new();

        for entry in self.processes.values_mut() {
            if entry.health_state == ProcessHealthState::Terminated {
                continue;
            }

            let elapsed = current_time_secs.saturating_sub(entry.last_heartbeat_timestamp_secs);
            if elapsed >= self.hung_timeout_secs {
                entry.health_state = ProcessHealthState::Hung;
                entry.consecutive_timeouts += 1;
                hung_pids.push(entry.pid);
            } else if elapsed > self.hung_timeout_secs / 2 {
                entry.health_state = ProcessHealthState::Degraded;
            } else {
                entry.health_state = ProcessHealthState::Healthy;
            }
        }

        hung_pids
    }

    /// Marks a hung process as recovered/restarted.
    pub fn recover_process(&mut self, pid: u32, current_time_secs: u64) {
        if let Some(entry) = self.processes.get_mut(&pid) {
            entry.health_state = ProcessHealthState::Healthy;
            entry.last_heartbeat_timestamp_secs = current_time_secs;
            entry.consecutive_timeouts = 0;
        }
    }

    pub fn get_health(&self, pid: u32) -> Option<ProcessHealthState> {
        self.processes.get(&pid).map(|e| e.health_state)
    }
}
