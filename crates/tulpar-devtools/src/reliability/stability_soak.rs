//! Long-Running Stability and Soak Testing Harness.
//! Conforms to M024:
//! - Tracks resource leaks (memory, OS handles, DOM nodes) over continuous navigation cycles.
//! - Validates engine durability under multi-hour soak workloads.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SoakIterationSnapshot {
    pub iteration: usize,
    pub allocated_memory_bytes: usize,
    pub open_file_handles: usize,
    pub live_dom_nodes: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SoakTestReport {
    pub total_iterations: usize,
    pub initial_memory_bytes: usize,
    pub final_memory_bytes: usize,
    pub memory_growth_bytes: isize,
    pub memory_leak_detected: bool,
    pub handle_leak_detected: bool,
}

pub struct StabilitySoakHarness {
    pub max_allowed_growth_bytes: usize,
    history: Vec<SoakIterationSnapshot>,
}

impl Default for StabilitySoakHarness {
    fn default() -> Self {
        Self::new(5 * 1024 * 1024) // Allow max 5 MiB growth across soak cycles for caches
    }
}

impl StabilitySoakHarness {
    pub fn new(max_allowed_growth_bytes: usize) -> Self {
        Self {
            max_allowed_growth_bytes,
            history: Vec::new(),
        }
    }

    /// Records snapshot of engine health at the conclusion of an iteration.
    pub fn record_iteration(&mut self, snapshot: SoakIterationSnapshot) {
        self.history.push(snapshot);
    }

    /// Evaluates accumulated soak iterations for memory and handle leaks.
    pub fn evaluate_stability(&self) -> Option<SoakTestReport> {
        let first = self.history.first()?;
        let last = self.history.last()?;

        let memory_growth =
            last.allocated_memory_bytes as isize - first.allocated_memory_bytes as isize;
        let memory_leak = memory_growth > self.max_allowed_growth_bytes as isize;
        let handle_leak = last.open_file_handles > first.open_file_handles + 5;

        Some(SoakTestReport {
            total_iterations: self.history.len(),
            initial_memory_bytes: first.allocated_memory_bytes,
            final_memory_bytes: last.allocated_memory_bytes,
            memory_growth_bytes: memory_growth,
            memory_leak_detected: memory_leak,
            handle_leak_detected: handle_leak,
        })
    }
}
