//! Per-origin permissions management and TLS certificate inspection.
//! Conforms to M021 browser shell requirements.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PermissionType {
    Geolocation,
    Camera,
    Microphone,
    Notifications,
    ClipboardRead,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PermissionState {
    Prompt,
    Granted,
    Denied,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CertificateDetails {
    pub subject: String,
    pub issuer: String,
    pub validity_from: String,
    pub validity_to: String,
    pub fingerprint_sha256: String,
    pub cipher_suite: String,
    pub is_valid: bool,
}

pub struct PermissionsManager {
    origin_permissions: HashMap<String, HashMap<PermissionType, PermissionState>>,
}

impl Default for PermissionsManager {
    fn default() -> Self {
        Self::new()
    }
}

impl PermissionsManager {
    pub fn new() -> Self {
        Self {
            origin_permissions: HashMap::new(),
        }
    }

    /// Queries the permission state for a specific origin and permission type.
    pub fn get_permission(&self, origin: &str, perm: PermissionType) -> PermissionState {
        self.origin_permissions
            .get(origin)
            .and_then(|map| map.get(&perm).copied())
            .unwrap_or(PermissionState::Prompt)
    }

    /// Sets or updates a permission state for an origin.
    pub fn set_permission(&mut self, origin: &str, perm: PermissionType, state: PermissionState) {
        self.origin_permissions
            .entry(origin.to_string())
            .or_default()
            .insert(perm, state);
    }

    /// Revokes a permission back to Prompt state.
    pub fn revoke_permission(&mut self, origin: &str, perm: PermissionType) {
        if let Some(map) = self.origin_permissions.get_mut(origin) {
            map.remove(&perm);
        }
    }

    /// Resets all permissions configured for an origin.
    pub fn reset_origin(&mut self, origin: &str) {
        self.origin_permissions.remove(origin);
    }
}
