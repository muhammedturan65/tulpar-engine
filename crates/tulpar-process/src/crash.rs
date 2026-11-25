//! Crash Reporting, Supervisor, and Tab Recovery Engine.
//!
//! Handles renderer crashes, GPU process failures, tab recovery,
//! and ensures all crash dumps are sanitized via SensitiveDataRedactor.

use crate::process::{ProcessId, ProcessKind};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tulpar_security::SensitiveDataRedactor;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SanitizedCrashReport {
    pub pid: ProcessId,
    pub kind: ProcessKind,
    pub exit_code: i32,
    pub sanitized_reason: String,
    pub timestamp_epoch_sec: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TabHealthState {
    Healthy,
    Crashed { exit_code: i32, reason: String },
    Reloading,
}

/// Supervisor monitoring tab health, recording crashes, and handling tab reload recovery.
#[derive(Debug, Default)]
pub struct CrashSupervisor {
    tab_to_process: HashMap<u32, ProcessId>,
    tab_states: HashMap<u32, TabHealthState>,
    crash_history: Vec<SanitizedCrashReport>,
}

impl CrashSupervisor {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_tab(&mut self, tab_id: u32, pid: ProcessId) {
        self.tab_to_process.insert(tab_id, pid);
        self.tab_states.insert(tab_id, TabHealthState::Healthy);
    }

    pub fn get_tab_state(&self, tab_id: u32) -> Option<&TabHealthState> {
        self.tab_states.get(&tab_id)
    }

    /// Handles a process crash event, sanitizing error logs and updating affected tabs.
    pub fn handle_process_crash(
        &mut self,
        pid: ProcessId,
        kind: ProcessKind,
        exit_code: i32,
        raw_reason: &str,
        timestamp: u64,
    ) -> SanitizedCrashReport {
        // Sanitize crash report using tulpar-security Redactor
        let sanitized_reason = SensitiveDataRedactor::redact_text(raw_reason);

        let report = SanitizedCrashReport {
            pid,
            kind,
            exit_code,
            sanitized_reason: sanitized_reason.clone(),
            timestamp_epoch_sec: timestamp,
        };

        self.crash_history.push(report.clone());

        // Update all tabs bound to this crashed process
        for (&tab_id, &tab_pid) in &self.tab_to_process {
            if tab_pid == pid {
                self.tab_states.insert(
                    tab_id,
                    TabHealthState::Crashed {
                        exit_code,
                        reason: sanitized_reason.clone(),
                    },
                );
            }
        }

        report
    }

    /// Reloads a crashed tab and reassigns it to a clean replacement process PID.
    pub fn reload_tab(&mut self, tab_id: u32, new_pid: ProcessId) -> bool {
        if let std::collections::hash_map::Entry::Occupied(mut e) =
            self.tab_to_process.entry(tab_id)
        {
            e.insert(new_pid);
            self.tab_states.insert(tab_id, TabHealthState::Healthy);
            true
        } else {
            false
        }
    }

    pub fn crash_reports(&self) -> &[SanitizedCrashReport] {
        &self.crash_history
    }
}
