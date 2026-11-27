//! Reliability Subsystem (M024).
//! Encompasses crash-free session metrics, hung renderer watchdog, OOM prevention, and stability soak harness.

pub mod crash_metrics;
pub mod oom_handler;
pub mod stability_soak;
pub mod watchdog;

pub use crash_metrics::PrivacySafeCrashMetrics;
pub use oom_handler::{MemoryFootprintSnapshot, OomMitigationAction, OomPreventionManager};
pub use stability_soak::{SoakIterationSnapshot, SoakTestReport, StabilitySoakHarness};
pub use watchdog::{HungRendererWatchdog, ProcessHealthState, ProcessHeartbeatEntry};
