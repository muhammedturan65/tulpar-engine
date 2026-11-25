//! W3C Permissions API Model and Lifecycle Store for Tulpar Engine.
//!
//! Manages permission states (Granted, Denied, Prompt) across origin boundaries,
//! session-scoped grants, persistence, and revocation.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PermissionType {
    Geolocation,
    Notifications,
    Camera,
    Microphone,
    ClipboardRead,
    ClipboardWrite,
    PersistentStorage,
    Downloads,
}

impl PermissionType {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Geolocation => "geolocation",
            Self::Notifications => "notifications",
            Self::Camera => "camera",
            Self::Microphone => "microphone",
            Self::ClipboardRead => "clipboard-read",
            Self::ClipboardWrite => "clipboard-write",
            Self::PersistentStorage => "persistent-storage",
            Self::Downloads => "downloads",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "geolocation" => Some(Self::Geolocation),
            "notifications" => Some(Self::Notifications),
            "camera" => Some(Self::Camera),
            "microphone" => Some(Self::Microphone),
            "clipboard-read" => Some(Self::ClipboardRead),
            "clipboard-write" => Some(Self::ClipboardWrite),
            "persistent-storage" => Some(Self::PersistentStorage),
            "downloads" => Some(Self::Downloads),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PermissionState {
    Granted,
    Denied,
    Prompt,
}

impl PermissionState {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Granted => "granted",
            Self::Denied => "denied",
            Self::Prompt => "prompt",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PermissionDescriptor {
    pub permission: PermissionType,
    pub origin: String,
    pub top_level_origin: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PermissionPromptDecision {
    AllowAlways,
    AllowThisSession,
    DenyAlways,
    DenyOnce,
    Dismiss,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionRecord {
    pub descriptor: PermissionDescriptor,
    pub state: PermissionState,
    pub is_session_only: bool,
    pub updated_at_epoch_sec: u64,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct PermissionManager {
    persistent_records: HashMap<PermissionDescriptor, PermissionRecord>,
    session_records: HashMap<PermissionDescriptor, PermissionRecord>,
}

impl PermissionManager {
    pub fn new() -> Self {
        Self {
            persistent_records: HashMap::new(),
            session_records: HashMap::new(),
        }
    }

    /// Queries the current permission state for an origin.
    /// Default state for unconfigured permissions is Prompt.
    pub fn query(&self, descriptor: &PermissionDescriptor) -> PermissionState {
        // Session records take precedence if present
        if let Some(record) = self.session_records.get(descriptor) {
            return record.state;
        }

        if let Some(record) = self.persistent_records.get(descriptor) {
            return record.state;
        }

        PermissionState::Prompt
    }

    /// Handles a user decision in response to a permission prompt.
    pub fn handle_decision(
        &mut self,
        descriptor: PermissionDescriptor,
        decision: PermissionPromptDecision,
        current_time_epoch_sec: u64,
    ) -> PermissionState {
        match decision {
            PermissionPromptDecision::AllowAlways => {
                let record = PermissionRecord {
                    descriptor: descriptor.clone(),
                    state: PermissionState::Granted,
                    is_session_only: false,
                    updated_at_epoch_sec: current_time_epoch_sec,
                };
                self.session_records.remove(&descriptor);
                self.persistent_records.insert(descriptor, record);
                PermissionState::Granted
            }
            PermissionPromptDecision::AllowThisSession => {
                let record = PermissionRecord {
                    descriptor: descriptor.clone(),
                    state: PermissionState::Granted,
                    is_session_only: true,
                    updated_at_epoch_sec: current_time_epoch_sec,
                };
                self.session_records.insert(descriptor, record);
                PermissionState::Granted
            }
            PermissionPromptDecision::DenyAlways => {
                let record = PermissionRecord {
                    descriptor: descriptor.clone(),
                    state: PermissionState::Denied,
                    is_session_only: false,
                    updated_at_epoch_sec: current_time_epoch_sec,
                };
                self.session_records.remove(&descriptor);
                self.persistent_records.insert(descriptor, record);
                PermissionState::Denied
            }
            PermissionPromptDecision::DenyOnce => {
                let record = PermissionRecord {
                    descriptor: descriptor.clone(),
                    state: PermissionState::Denied,
                    is_session_only: true,
                    updated_at_epoch_sec: current_time_epoch_sec,
                };
                self.session_records.insert(descriptor, record);
                PermissionState::Denied
            }
            PermissionPromptDecision::Dismiss => {
                // Dismissing keeps it as prompt without storing a permanent grant/deny
                PermissionState::Prompt
            }
        }
    }

    /// Explicitly revokes / resets a permission back to Prompt state.
    pub fn revoke(&mut self, descriptor: &PermissionDescriptor) -> bool {
        let removed_session = self.session_records.remove(descriptor).is_some();
        let removed_persistent = self.persistent_records.remove(descriptor).is_some();
        removed_session || removed_persistent
    }

    /// Resets all permissions for a given origin (e.g. site settings reset).
    pub fn reset_origin(&mut self, origin: &str) {
        self.session_records
            .retain(|desc, _| desc.origin != origin);
        self.persistent_records
            .retain(|desc, _| desc.origin != origin);
    }

    /// Clears all session-scoped permissions (called on browser restart or tab close).
    pub fn clear_session_permissions(&mut self) {
        self.session_records.clear();
    }

    /// Returns a list of all active permission records.
    pub fn list_all(&self) -> Vec<PermissionRecord> {
        let mut list = Vec::new();
        for record in self.persistent_records.values() {
            list.push(record.clone());
        }
        for record in self.session_records.values() {
            if !self.persistent_records.contains_key(&record.descriptor) {
                list.push(record.clone());
            }
        }
        list
    }

    /// Serializes persistent records to JSON string.
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        let records: Vec<&PermissionRecord> = self.persistent_records.values().collect();
        serde_json::to_string_pretty(&records)
    }

    /// Deserializes persistent records from JSON string.
    pub fn from_json(json_str: &str) -> Result<Self, serde_json::Error> {
        let records: Vec<PermissionRecord> = serde_json::from_str(json_str)?;
        let mut manager = Self::new();
        for record in records {
            manager
                .persistent_records
                .insert(record.descriptor.clone(), record);
        }
        Ok(manager)
    }
}
