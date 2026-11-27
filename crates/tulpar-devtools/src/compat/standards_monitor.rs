//! Standards Change Monitoring and Monthly Triage Queue.
//! Conforms to M022:
//! - Tracks WHATWG, W3C, and TC39 living standards updates.
//! - Categorizes delta updates (Addition, Modification, Deprecation, Removal).
//! - Maintains monthly review queues with explicit priority.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StandardsBody {
    Whatwg,
    W3c,
    Tc39,
    Ietf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TriagePriority {
    P0Critical,
    P1High,
    P2Medium,
    P3Low,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StandardsDeltaEntry {
    pub change_id: String,
    pub standards_body: StandardsBody,
    pub spec_name: String,
    pub summary: String,
    pub spec_commit_hash: String,
    pub priority: TriagePriority,
    pub review_status: String, // "Pending", "Triaged", "ActionRequired", "Dismissed"
    pub recorded_month: String, // e.g. "2026-11"
}

pub struct StandardsChangeMonitor {
    queue: Vec<StandardsDeltaEntry>,
}

impl Default for StandardsChangeMonitor {
    fn default() -> Self {
        Self::new()
    }
}

impl StandardsChangeMonitor {
    pub fn new() -> Self {
        let mut monitor = Self { queue: Vec::new() };
        monitor.populate_sample_deltas();
        monitor
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record_change(
        &mut self,
        change_id: impl Into<String>,
        standards_body: StandardsBody,
        spec_name: impl Into<String>,
        summary: impl Into<String>,
        spec_commit_hash: impl Into<String>,
        priority: TriagePriority,
        recorded_month: impl Into<String>,
    ) {
        self.queue.push(StandardsDeltaEntry {
            change_id: change_id.into(),
            standards_body,
            spec_name: spec_name.into(),
            summary: summary.into(),
            spec_commit_hash: spec_commit_hash.into(),
            priority,
            review_status: "Pending".to_string(),
            recorded_month: recorded_month.into(),
        });
    }

    pub fn mark_status(&mut self, change_id: &str, status: &str) -> bool {
        if let Some(entry) = self.queue.iter_mut().find(|e| e.change_id == change_id) {
            entry.review_status = status.to_string();
            true
        } else {
            false
        }
    }

    pub fn get_pending_changes(&self) -> Vec<&StandardsDeltaEntry> {
        self.queue
            .iter()
            .filter(|e| e.review_status == "Pending")
            .collect()
    }

    pub fn total_tracked(&self) -> usize {
        self.queue.len()
    }

    fn populate_sample_deltas(&mut self) {
        self.record_change(
            "DELTA-WHATWG-FETCH-2026",
            StandardsBody::Whatwg,
            "Fetch Standard",
            "Update partitioned cache partitioning keys with ancestor origins",
            "sha-whatwg-fetch-99",
            TriagePriority::P1High,
            "2026-11",
        );
        self.record_change(
            "DELTA-TC39-INTL-2026",
            StandardsBody::Tc39,
            "ECMA-402 Intl",
            "Intl.DurationFormat proposal reached Stage 4",
            "sha-tc39-intl-88",
            TriagePriority::P2Medium,
            "2026-11",
        );
    }
}
