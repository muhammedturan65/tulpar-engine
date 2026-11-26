//! Security primitives, Origin model, Same-Site logic, OS Sandboxing,
//! Capability-based IPC, CSP, and W3C Permissions for Tulpar Engine.

pub mod cross_origin_policy;
pub mod csp;
pub mod exhaustion;
pub mod ipc;
pub mod origin;
pub mod permission;
pub mod psl;
pub mod redaction;
pub mod sandbox;
pub mod threat_model;

pub use cross_origin_policy::{
    CoepPolicy, CoopPolicy, CorbEngine, CorpPolicy, CrossOriginSecurityContext,
};
pub use csp::{
    ContentSecurityPolicy, CspDirective, CspSource, MixedContentChecker, MixedContentDecision,
    MixedContentType,
};
pub use exhaustion::{ExhaustionError, ExhaustionLimits};
pub use ipc::{IpcMessage, IpcPayload, IpcSecurityValidator, IpcSecurityViolation, ProcessRole};
pub use origin::Origin;
pub use permission::{
    PermissionDescriptor, PermissionManager, PermissionPromptDecision, PermissionRecord,
    PermissionState, PermissionType,
};
pub use psl::{get_schemeful_site, PublicSuffixList, RuleEntry, SuffixKind};
pub use redaction::SensitiveDataRedactor;
pub use sandbox::{
    LinuxMitigationPolicy, MacOsMitigationPolicy, PlatformKind, PlatformSandboxReport,
    ProcessSandboxPolicy, ProcessSandboxedRole, SandboxTier, ThreeOsSandboxMatrix,
    WindowsMitigationPolicy,
};
pub use threat_model::{AttackSurfaceInventory, RiskSeverity, ThreatCategory, ThreatInventoryItem};
