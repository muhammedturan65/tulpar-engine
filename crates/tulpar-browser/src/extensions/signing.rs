//! Extension Package Signing, Revocation List, and Anti-Downgrade Defense (ADR-0030).
//!
//! Enforces:
//! - Ed25519 digital signature verification over extension package bundles.
//! - Monotonic version enforcement (downgrade prevention: cannot install version <= current).
//! - Extension ID and developer public key revocation list enforcement.

use std::collections::HashSet;
use std::fmt;
use tulpar_security::crypto::{digest_sha256, ed25519_verify};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SigningError {
    InvalidSignature,
    RevokedExtension(String),
    RevokedPublicKey(String),
    DowngradeRejected { current: String, attempted: String },
    MalformedPackage(String),
}

impl fmt::Display for SigningError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSignature => write!(f, "Invalid cryptographic package signature (Ed25519)"),
            Self::RevokedExtension(id) => write!(
                f,
                "Extension '{}' has been revoked by security policy and cannot be loaded",
                id
            ),
            Self::RevokedPublicKey(pk) => write!(
                f,
                "Developer public key '{}' has been revoked by security policy",
                pk
            ),
            Self::DowngradeRejected { current, attempted } => write!(
                f,
                "Extension downgrade rejected: attempted version '{}' <= currently installed version '{}'",
                attempted, current
            ),
            Self::MalformedPackage(e) => write!(f, "Malformed extension package: {}", e),
        }
    }
}

impl std::error::Error for SigningError {}

/// Extension trust manager maintaining active revocations and installed versions.
#[derive(Debug, Clone, Default)]
pub struct ExtensionTrustManager {
    revoked_extension_ids: HashSet<String>,
    revoked_public_keys: HashSet<String>,
    installed_versions: std::collections::HashMap<String, String>,
}

impl ExtensionTrustManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// Derives standard 32-character extension ID from public key bytes.
    pub fn derive_extension_id(public_key_bytes: &[u8]) -> String {
        let hash = digest_sha256(public_key_bytes);
        // Convert first 16 bytes (32 hex nibbles) to standard lowercase extension ID
        let mut id = String::with_capacity(32);
        for b in &hash[..16] {
            let high = (b >> 4) & 0x0f;
            let low = b & 0x0f;
            id.push((b'a' + high) as char);
            id.push((b'a' + low) as char);
        }
        id
    }

    pub fn revoke_extension_id(&mut self, extension_id: &str) {
        self.revoked_extension_ids.insert(extension_id.to_string());
    }

    pub fn revoke_public_key(&mut self, public_key_hex: &str) {
        self.revoked_public_keys.insert(public_key_hex.to_string());
    }

    pub fn register_installed_version(&mut self, extension_id: &str, version: &str) {
        self.installed_versions.insert(extension_id.to_string(), version.to_string());
    }

    /// Validates an extension package against signature, revocation list, and anti-downgrade.
    pub fn verify_and_authorize_package(
        &self,
        public_key_bytes: &[u8],
        package_payload: &[u8],
        signature_bytes: &[u8],
        candidate_version: &str,
    ) -> Result<String, SigningError> {
        let extension_id = Self::derive_extension_id(public_key_bytes);
        let public_key_hex = hex_encode(public_key_bytes);

        // 1. Check revocation list
        if self.revoked_extension_ids.contains(&extension_id) {
            return Err(SigningError::RevokedExtension(extension_id));
        }
        if self.revoked_public_keys.contains(&public_key_hex) {
            return Err(SigningError::RevokedPublicKey(public_key_hex));
        }

        // 2. Anti-downgrade check (if already installed)
        if let Some(current_ver) = self.installed_versions.get(&extension_id) {
            if !is_version_greater(candidate_version, current_ver) {
                return Err(SigningError::DowngradeRejected {
                    current: current_ver.clone(),
                    attempted: candidate_version.to_string(),
                });
            }
        }

        // 3. Cryptographic signature verification
        ed25519_verify(public_key_bytes, package_payload, signature_bytes)
            .map_err(|_| SigningError::InvalidSignature)?;

        Ok(extension_id)
    }
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push_str(&format!("{:02x}", b));
    }
    s
}

/// Checks if version `a` is strictly greater than version `b`.
pub fn is_version_greater(a: &str, b: &str) -> bool {
    let a_parts: Vec<u64> = a
        .split(|c: char| !c.is_ascii_digit())
        .filter_map(|s| s.parse::<u64>().ok())
        .collect();
    let b_parts: Vec<u64> = b
        .split(|c: char| !c.is_ascii_digit())
        .filter_map(|s| s.parse::<u64>().ok())
        .collect();

    for i in 0..std::cmp::max(a_parts.len(), b_parts.len()) {
        let av = a_parts.get(i).copied().unwrap_or(0);
        let bv = b_parts.get(i).copied().unwrap_or(0);
        if av > bv {
            return true;
        } else if av < bv {
            return false;
        }
    }
    false
}
