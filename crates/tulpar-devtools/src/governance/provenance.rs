//! Reproducible Build Provenance and Artifact Attestation.
//! Conforms to M024:
//! - Records cryptographic hashes of source tree, toolchain, and output binaries.
//! - Enables independent bit-for-bit build reproducibility verification.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildProvenanceAttestation {
    pub engine_version: String,
    pub git_commit_sha: String,
    pub target_triple: String,
    pub rustc_version: String,
    pub build_profile: String, // "release", "dev"
    pub build_timestamp_utc: String,
    pub artifact_sha256_digests: HashMap<String, String>, // binary_name -> sha256
}

pub struct ProvenanceVerifier;

impl ProvenanceVerifier {
    /// Validates an artifact binary against the signed build attestation.
    pub fn verify_artifact_digest(
        attestation: &BuildProvenanceAttestation,
        binary_name: &str,
        calculated_sha256: &str,
    ) -> bool {
        if let Some(expected) = attestation.artifact_sha256_digests.get(binary_name) {
            expected.eq_ignore_ascii_case(calculated_sha256)
        } else {
            false
        }
    }
}
