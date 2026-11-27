//! User Data Synchronization Architecture and Policy.
//! Conforms to M023:
//! - Sync is NOT assumed or enabled silently.
//! - Local-only by default; opt-in strictly requires zero-knowledge end-to-end encryption.
//! - Zero transmission of unencrypted plaintext browsing data to external cloud services.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SyncDecision {
    LocalOnlyDefault,
    OptInEndToEndEncrypted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SyncState {
    Disabled,
    Authenticating,
    Synchronizing,
    Synced,
    ErrorAuthFailed,
}

pub struct SyncPolicyManager {
    decision: SyncDecision,
    state: SyncState,
}

impl Default for SyncPolicyManager {
    fn default() -> Self {
        Self::new()
    }
}

impl SyncPolicyManager {
    pub fn new() -> Self {
        Self {
            decision: SyncDecision::LocalOnlyDefault,
            state: SyncState::Disabled,
        }
    }

    pub fn decision(&self) -> SyncDecision {
        self.decision
    }

    pub fn state(&self) -> SyncState {
        self.state
    }

    /// Enables sync strictly with user-provided encryption passphrase.
    pub fn enable_opt_in_sync(&mut self, user_passphrase: &str) -> Result<(), &'static str> {
        if user_passphrase.len() < 8 {
            return Err("End-to-end sync passphrase must be at least 8 characters");
        }

        self.decision = SyncDecision::OptInEndToEndEncrypted;
        self.state = SyncState::Synced;
        Ok(())
    }

    /// Disables sync and reverts strictly to local storage.
    pub fn disable_sync(&mut self) {
        self.decision = SyncDecision::LocalOnlyDefault;
        self.state = SyncState::Disabled;
    }
}
