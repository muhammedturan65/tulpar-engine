//! Security primitives, Origin model, Same-Site logic, OS Sandboxing,
//! Capability-based IPC, CSP, W3C Permissions, Fingerprinting Defenses,
//! Tracking Protection, and Privacy Policies for Tulpar Engine.

pub mod cross_origin_policy;
pub mod crypto;
pub mod csp;
pub mod exhaustion;
pub mod fingerprinting;
pub mod ipc;
pub mod origin;
pub mod permission;
pub mod psl;
pub mod redaction;
pub mod sandbox;
pub mod telemetry_privacy;
pub mod threat_model;
pub mod tracking_protection;

pub use cross_origin_policy::{
    CoepPolicy, CoopPolicy, CorbEngine, CorpPolicy, CrossOriginSecurityContext,
};
pub use crypto::{
    aes_gcm_decrypt, aes_gcm_encrypt, digest_sha256, digest_sha384, digest_sha512,
    ed25519_generate_keypair, ed25519_sign, ed25519_verify, get_random_values, hmac_sha256_sign,
    hmac_sha256_verify, random_uuid,
};
pub use csp::{
    ContentSecurityPolicy, CspDirective, CspSource, MixedContentChecker, MixedContentDecision,
    MixedContentType,
};
pub use exhaustion::{ExhaustionError, ExhaustionLimits};
pub use fingerprinting::{FingerprintSurfaceEntry, FingerprintSurfaceKind, FingerprintingDefenses};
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
pub use telemetry_privacy::{
    sanitize_user_file_paths, PrivacySettings, ScrubbedCrashReport, TelemetryPrivacyManager,
};
pub use threat_model::{AttackSurfaceInventory, RiskSeverity, ThreatCategory, ThreatInventoryItem};
pub use tracking_protection::{TrackingProtectionDecision, TrackingProtectionEngine};
