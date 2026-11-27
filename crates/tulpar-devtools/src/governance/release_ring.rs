//! Release Ring Governance, Anti-Rollback Protection, and Emergency Patch Pipeline.
//! Conforms to M024:
//! - Multi-ring distribution: Canary, Beta, Stable.
//! - Anti-rollback validation to prevent downgrade attacks.
//! - Emergency hotfix path for Critical security CVEs.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ReleaseRing {
    Canary, // Daily automated builds
    Beta,   // Feature-frozen stabilization channel
    Stable, // Production GA train
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignedReleaseManifest {
    pub ring: ReleaseRing,
    pub version: String,
    pub min_version_allowed: String, // Anti-rollback lower bound
    pub package_url: String,
    pub package_sha256: String,
    pub ed25519_signature: String,
    pub release_notes_summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmergencyHotfixDescriptor {
    pub cve_id: String,
    pub affected_subsystem: String,
    pub severity: String, // "Critical", "High"
    pub bypass_standard_freeze: bool,
    pub authorized_lead_signature: String,
}

pub struct ReleaseRingManager;

impl ReleaseRingManager {
    /// Evaluates if an update is permitted by anti-rollback policy.
    pub fn validate_update(
        current_version: &str,
        manifest: &SignedReleaseManifest,
    ) -> Result<(), &'static str> {
        if manifest.package_sha256.len() != 64 {
            return Err("Invalid package SHA-256 digest length");
        }
        if manifest.ed25519_signature.is_empty() {
            return Err("Missing cryptographic signature on release manifest");
        }

        // Compare versions (simple major.minor.patch tuple parsing)
        let parse_ver = |v: &str| -> (u32, u32, u32) {
            let parts: Vec<u32> = v
                .trim_start_matches('v')
                .split('.')
                .filter_map(|p| p.parse::<u32>().ok())
                .collect();
            (
                parts.first().copied().unwrap_or(0),
                parts.get(1).copied().unwrap_or(0),
                parts.get(2).copied().unwrap_or(0),
            )
        };

        let current = parse_ver(current_version);
        let target = parse_ver(&manifest.version);
        let min_allowed = parse_ver(&manifest.min_version_allowed);

        // Disallow downgrades
        if target < current {
            return Err("Downgrade rejected: target version is older than current running version");
        }

        // Disallow versions beneath rollback threshold
        if target < min_allowed {
            return Err(
                "Update blocked: target version is below minimum allowed security threshold",
            );
        }

        Ok(())
    }

    /// Evaluates emergency hotfix authorization for critical vulnerabilities.
    pub fn authorize_emergency_hotfix(
        descriptor: &EmergencyHotfixDescriptor,
    ) -> Result<(), &'static str> {
        if descriptor.severity != "Critical" && descriptor.severity != "High" {
            return Err("Emergency fast-track requires Critical or High vulnerability severity");
        }
        if descriptor.authorized_lead_signature.is_empty() {
            return Err("Emergency hotfix requires valid security lead signature");
        }
        Ok(())
    }
}
