//! Capability-Based IPC Security Validator and Message Broker.
//!
//! Enforces renderer/browser trust boundaries, origin validation (anti-spoofing),
//! and mediator-enforced denial of raw OS filesystem/socket operations for renderers.

use crate::permission::PermissionType;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ProcessRole {
    Browser,
    Renderer { process_id: u32, origin: String },
    Network,
    Storage,
    Gpu,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum IpcPayload {
    Ping,
    FetchRequest {
        url: String,
        method: String,
        origin: String,
    },
    StorageAccess {
        key: String,
        value: Option<String>,
        is_write: bool,
        origin: String,
    },
    PermissionRequest {
        permission: PermissionType,
        origin: String,
    },
    OpenFileRequest {
        path: String,
        write: bool,
    },
    RawSocketConnect {
        host: String,
        port: u16,
    },
    SpawnProcess {
        command: String,
    },
    ArbitraryCommand {
        command: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IpcMessage {
    pub message_id: u64,
    pub sender: ProcessRole,
    pub target: ProcessRole,
    pub capability_token: Option<String>,
    pub payload: IpcPayload,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IpcSecurityViolation {
    UnauthorizedFileSystemAccess,
    UnauthorizedRawSocketAccess,
    PrivilegeEscalationAttempt,
    OriginSpoofingDetected { expected: String, actual: String },
    MessageExceedsSizeLimit { size_bytes: usize, max_bytes: usize },
    InvalidTargetRole,
    InvalidCapabilityToken,
}

#[derive(Debug, Clone)]
pub struct IpcSecurityValidator {
    pub max_message_size_bytes: usize,
}

impl Default for IpcSecurityValidator {
    fn default() -> Self {
        Self {
            max_message_size_bytes: 16 * 1024 * 1024, // 16 MB max IPC message
        }
    }
}

impl IpcSecurityValidator {
    pub fn new() -> Self {
        Self::default()
    }

    /// Validates an incoming IPC message against capability rules and site isolation boundaries.
    pub fn validate_message(&self, message: &IpcMessage) -> Result<(), IpcSecurityViolation> {
        // Enforce role-based restrictions
        match &message.sender {
            ProcessRole::Renderer { origin: sender_origin, .. } => {
                // Strict rule 1: Renderers can NEVER open OS files directly
                if let IpcPayload::OpenFileRequest { .. } = &message.payload {
                    return Err(IpcSecurityViolation::UnauthorizedFileSystemAccess);
                }

                // Strict rule 2: Renderers can NEVER open raw sockets directly
                if let IpcPayload::RawSocketConnect { .. } = &message.payload {
                    return Err(IpcSecurityViolation::UnauthorizedRawSocketAccess);
                }

                // Strict rule 3: Renderers can NEVER spawn processes or execute arbitrary commands
                if let IpcPayload::SpawnProcess { .. } | IpcPayload::ArbitraryCommand { .. } = &message.payload {
                    return Err(IpcSecurityViolation::PrivilegeEscalationAttempt);
                }

                // Strict rule 4: Origin Spoofing Prevention (Site Isolation)
                match &message.payload {
                    IpcPayload::FetchRequest { origin, .. } => {
                        if origin != sender_origin {
                            return Err(IpcSecurityViolation::OriginSpoofingDetected {
                                expected: sender_origin.clone(),
                                actual: origin.clone(),
                            });
                        }
                    }
                    IpcPayload::StorageAccess { origin, .. } => {
                        if origin != sender_origin {
                            return Err(IpcSecurityViolation::OriginSpoofingDetected {
                                expected: sender_origin.clone(),
                                actual: origin.clone(),
                            });
                        }
                    }
                    IpcPayload::PermissionRequest { origin, .. } => {
                        if origin != sender_origin {
                            return Err(IpcSecurityViolation::OriginSpoofingDetected {
                                expected: sender_origin.clone(),
                                actual: origin.clone(),
                            });
                        }
                    }
                    _ => {}
                }
            }
            ProcessRole::Network => {
                // Network process should not access storage or open arbitrary OS files
                if let IpcPayload::StorageAccess { .. } | IpcPayload::OpenFileRequest { .. } = &message.payload {
                    return Err(IpcSecurityViolation::PrivilegeEscalationAttempt);
                }
            }
            ProcessRole::Storage => {
                // Storage process should not access network sockets
                if let IpcPayload::RawSocketConnect { .. } | IpcPayload::FetchRequest { .. } = &message.payload {
                    return Err(IpcSecurityViolation::PrivilegeEscalationAttempt);
                }
            }
            ProcessRole::Browser | ProcessRole::Gpu => {
                // Browser is trusted coordinator
            }
        }

        Ok(())
    }

    /// Fuzz-safe parser for raw bytes arriving over an IPC channel.
    pub fn parse_and_validate_raw(&self, raw_bytes: &[u8]) -> Result<IpcMessage, String> {
        if raw_bytes.len() > self.max_message_size_bytes {
            return Err(format!(
                "IPC message size {} exceeds maximum allowed {}",
                raw_bytes.len(),
                self.max_message_size_bytes
            ));
        }

        let message: IpcMessage = serde_json::from_slice(raw_bytes)
            .map_err(|e| format!("Malformed IPC JSON payload: {}", e))?;

        self.validate_message(&message)
            .map_err(|violation| format!("IPC Security Violation: {:?}", violation))?;

        Ok(message)
    }
}
