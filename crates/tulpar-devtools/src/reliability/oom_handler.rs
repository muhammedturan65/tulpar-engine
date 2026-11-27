//! Out-Of-Memory (OOM) Prevention and Mitigation.
//! Conforms to M024:
//! - Multi-tier memory threshold actions to prevent catastrophic process termination.
//! - Cache purge and background memory compaction.

use crate::performance::MemoryPressureLevel;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryFootprintSnapshot {
    pub current_allocated_bytes: usize,
    pub max_quota_bytes: usize,
    pub cached_assets_bytes: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OomMitigationAction {
    None,
    PurgePartialCaches { bytes_to_release: usize },
    PurgeAllVolatileMemory { bytes_to_release: usize },
    EmergencyProcessTermination { target_pid: Option<u32> },
}

pub struct OomPreventionManager {
    pub quota_bytes: usize,
    pub moderate_threshold_pct: f64, // e.g. 70%
    pub critical_threshold_pct: f64, // e.g. 85%
    pub imminent_threshold_pct: f64, // e.g. 95%
}

impl Default for OomPreventionManager {
    fn default() -> Self {
        Self::new(1024 * 1024 * 1024) // 1 GiB default process quota
    }
}

impl OomPreventionManager {
    pub fn new(quota_bytes: usize) -> Self {
        Self {
            quota_bytes,
            moderate_threshold_pct: 70.0,
            critical_threshold_pct: 85.0,
            imminent_threshold_pct: 95.0,
        }
    }

    /// Evaluates current memory usage and determines pressure level.
    pub fn evaluate_pressure(&self, current_allocated_bytes: usize) -> MemoryPressureLevel {
        let usage_pct = (current_allocated_bytes as f64 / self.quota_bytes as f64) * 100.0;
        if usage_pct >= self.imminent_threshold_pct {
            MemoryPressureLevel::OomImminent
        } else if usage_pct >= self.critical_threshold_pct {
            MemoryPressureLevel::CriticalPressure
        } else if usage_pct >= self.moderate_threshold_pct {
            MemoryPressureLevel::ModeratePressure
        } else {
            MemoryPressureLevel::Normal
        }
    }

    /// Formulates mitigation response action based on memory pressure.
    pub fn determine_mitigation(
        &self,
        snapshot: &MemoryFootprintSnapshot,
        worst_process_pid: Option<u32>,
    ) -> OomMitigationAction {
        match self.evaluate_pressure(snapshot.current_allocated_bytes) {
            MemoryPressureLevel::Normal => OomMitigationAction::None,
            MemoryPressureLevel::ModeratePressure => OomMitigationAction::PurgePartialCaches {
                bytes_to_release: snapshot.cached_assets_bytes / 2,
            },
            MemoryPressureLevel::CriticalPressure => OomMitigationAction::PurgeAllVolatileMemory {
                bytes_to_release: snapshot.cached_assets_bytes,
            },
            MemoryPressureLevel::OomImminent => OomMitigationAction::EmergencyProcessTermination {
                target_pid: worst_process_pid,
            },
        }
    }
}
