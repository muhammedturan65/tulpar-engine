//! Web Standards Coverage, WPT Triage, Interop Bug Tracker & Real-World Compatibility.
//! Conforms to Milestone M022 specification and ADR-0016.

pub mod matrix;
pub mod quirks;
pub mod real_world;
pub mod standards_monitor;
pub mod triage_dashboard;

pub use matrix::{SpecCapabilityEntry, StandardDomain, StandardsCapabilityMatrix, SupportStatus};
pub use quirks::{
    CompatIntervention, CompatInterventionRegistry, CompatInterventionType, DoctypeSnifferRegistry,
    DocumentCompatMode, QuirksEngine, QuirksLayoutFlags, VendorPrefixResolver,
};
pub use real_world::{
    ArtifactBundle, RealWorldCompatibilityHarness, RepresentativeCategory, TestEnvironmentConfig,
};
pub use standards_monitor::{
    StandardsBody, StandardsChangeMonitor, StandardsDeltaEntry, TriagePriority,
};
pub use triage_dashboard::{
    InteropBugEntry, InteropBugTracker, TriageCategory, WptTriageDashboard, WptTriageItem,
};
