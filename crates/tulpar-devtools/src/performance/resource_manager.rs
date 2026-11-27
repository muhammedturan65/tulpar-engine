//! Memory Pressure Monitoring, Tab Discarding, and Process Priority Scheduling.
//! Conforms to M024:
//! - Memory pressure detection and responsive mitigation.
//! - Smart tab discarding based on audio playback, visibility, and LRU recency.
//! - Background timer throttling and renderer scheduling priorities.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum MemoryPressureLevel {
    Normal,
    ModeratePressure,
    CriticalPressure,
    OomImminent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TabDiscardState {
    Active,
    Background,
    Throttled,
    Discarded,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscardCandidate {
    pub tab_id: u64,
    pub title: String,
    pub is_active_tab: bool,
    pub is_audio_playing: bool,
    pub last_accessed_timestamp_secs: u64,
    pub estimated_memory_bytes: usize,
    pub discard_state: TabDiscardState,
}

pub struct TabDiscarder;

impl TabDiscarder {
    /// Selects the best candidate tab to discard under memory pressure.
    /// Audio-playing tabs and currently active tabs are strictly protected.
    /// Oldest accessed (LRU) background tabs are prioritized.
    pub fn select_discard_candidate(
        candidates: &mut [DiscardCandidate],
        current_time_secs: u64,
    ) -> Option<&mut DiscardCandidate> {
        let mut best_index: Option<usize> = None;
        let mut oldest_access = u64::MAX;

        for (i, tab) in candidates.iter().enumerate() {
            // Protected tabs cannot be discarded
            if tab.is_active_tab
                || tab.is_audio_playing
                || tab.discard_state == TabDiscardState::Discarded
            {
                continue;
            }

            if tab.last_accessed_timestamp_secs < oldest_access {
                oldest_access = tab.last_accessed_timestamp_secs;
                best_index = Some(i);
            }
        }

        let _ = current_time_secs;
        best_index.map(|idx| &mut candidates[idx])
    }

    /// Discards a tab, marking its state as Discarded and returning released bytes.
    pub fn discard_tab(candidate: &mut DiscardCandidate) -> usize {
        if candidate.discard_state != TabDiscardState::Discarded {
            candidate.discard_state = TabDiscardState::Discarded;
            candidate.estimated_memory_bytes
        } else {
            0
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProcessPriority {
    Foreground,
    Background,
    Throttled,
}

pub struct ProcessPriorityScheduler;

impl ProcessPriorityScheduler {
    /// Determines scheduling priority and timer resolution based on tab visibility.
    pub fn determine_priority(
        is_visible: bool,
        is_audio_playing: bool,
        is_minimized: bool,
    ) -> ProcessPriority {
        if is_visible && !is_minimized {
            ProcessPriority::Foreground
        } else if is_audio_playing {
            // Audio-playing background tabs maintain foreground responsiveness for audio pipeline
            ProcessPriority::Foreground
        } else if is_minimized {
            ProcessPriority::Throttled
        } else {
            ProcessPriority::Background
        }
    }

    /// Returns recommended JavaScript timer interval clamp (in milliseconds) for given priority.
    pub fn timer_interval_clamp_ms(priority: ProcessPriority) -> u64 {
        match priority {
            ProcessPriority::Foreground => 4, // Standard WHATWG 4ms clamp for nested timers
            ProcessPriority::Background => 1000, // 1-second throttling in background
            ProcessPriority::Throttled => 10_000, // 10-second aggressive throttling when minimized
        }
    }
}
