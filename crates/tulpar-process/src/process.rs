//! Process Model, Process Roles, and Execution Modes for Tulpar Engine.
//!
//! Conforms to architecture/process-model.md multi-process boundaries:
//! Browser (trusted coordinator), Renderer (strict sandbox, site-isolated),
//! GPU (isolated compositor), Network, and Storage processes.

use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ProcessKind {
    Browser,
    Renderer,
    Gpu,
    Network,
    Storage,
    Utility,
}

impl fmt::Display for ProcessKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Browser => write!(f, "Browser Coordinator (Trusted)"),
            Self::Renderer => write!(f, "Renderer (Strict Sandbox)"),
            Self::Gpu => write!(f, "GPU Compositor (Sandbox)"),
            Self::Network => write!(f, "Network Stack (Semi-Trusted)"),
            Self::Storage => write!(f, "Storage Engine (Partitioned)"),
            Self::Utility => write!(f, "Utility Worker"),
        }
    }
}

pub type ProcessId = u32;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProcessState {
    Spawning,
    Ready,
    Busy,
    Crashed { exit_code: i32, reason: String },
    Terminated,
}

impl ProcessState {
    pub fn is_alive(&self) -> bool {
        matches!(self, Self::Spawning | Self::Ready | Self::Busy)
    }
}

impl fmt::Display for ProcessState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spawning => write!(f, "Spawning"),
            Self::Ready => write!(f, "Ready"),
            Self::Busy => write!(f, "Busy"),
            Self::Crashed { exit_code, reason } => {
                write!(f, "Crashed(code: {}, reason: {})", exit_code, reason)
            }
            Self::Terminated => write!(f, "Terminated"),
        }
    }
}

/// Execution mode declaration: distinguishes true multiprocess boundaries
/// from explicit single-process fallback mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProcessExecutionMode {
    /// True Multi-Process architecture with isolated OS boundaries and IPC.
    MultiProcess,
    /// Explicit single-process fallback mode (for unit testing, CI, or embedded environments).
    SingleProcessFallback,
}

impl fmt::Display for ProcessExecutionMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MultiProcess => write!(f, "Multi-Process (Kernel/IPC Isolated)"),
            Self::SingleProcessFallback => {
                write!(f, "Single-Process Fallback (No OS Process Boundary)")
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessMetadata {
    pub pid: ProcessId,
    pub kind: ProcessKind,
    pub assigned_site: Option<String>,
    pub state: ProcessState,
    pub execution_mode: ProcessExecutionMode,
    pub memory_bytes: usize,
    pub last_heartbeat_epoch_sec: u64,
}

impl ProcessMetadata {
    pub fn new(
        pid: ProcessId,
        kind: ProcessKind,
        assigned_site: Option<String>,
        mode: ProcessExecutionMode,
        timestamp: u64,
    ) -> Self {
        Self {
            pid,
            kind,
            assigned_site,
            state: ProcessState::Ready,
            execution_mode: mode,
            memory_bytes: 0,
            last_heartbeat_epoch_sec: timestamp,
        }
    }

    /// Verifies honest capability claim: if in single-process mode,
    /// cannot claim OS-level multi-process isolation.
    pub fn is_honest_isolation_claim(&self) -> bool {
        if self.execution_mode == ProcessExecutionMode::SingleProcessFallback {
            self.kind == ProcessKind::Browser || self.kind == ProcessKind::Renderer
        } else {
            true
        }
    }
}
