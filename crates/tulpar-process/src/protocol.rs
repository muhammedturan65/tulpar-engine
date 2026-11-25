//! Strongly-Typed IPC Protocol, Versioning, and Message Schema.
//!
//! Enforces schema version negotiation (PROTOCOL_VERSION = 1), typed message envelopes,
//! and validation against malformed or hostile payloads.

use crate::process::{ProcessId, ProcessKind};
use serde::{Deserialize, Serialize};
use std::fmt;

pub const CURRENT_PROTOCOL_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProcessIpcPayload {
    Handshake {
        version: u32,
        role: ProcessKind,
        site: Option<String>,
    },
    HandshakeAck {
        success: bool,
        session_id: String,
    },
    Heartbeat {
        timestamp: u64,
    },
    HeartbeatAck {
        timestamp: u64,
    },
    NavigateTo {
        target_url: String,
        schemeful_site: String,
    },
    RenderFrame {
        frame_id: u64,
        width: u32,
        height: u32,
        shmem_id: Option<String>,
    },
    FrameReady {
        frame_id: u64,
    },
    FetchMediated {
        url: String,
        method: String,
        origin: String,
    },
    StorageMediated {
        key: String,
        value: Option<String>,
        is_write: bool,
        origin: String,
    },
    ProcessPanic {
        error_message: String,
    },
    GracefulShutdown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProcessIpcEnvelope {
    pub message_id: u64,
    pub version: u32,
    pub sender_pid: ProcessId,
    pub target_pid: ProcessId,
    pub payload: ProcessIpcPayload,
}

impl ProcessIpcEnvelope {
    pub fn new(
        message_id: u64,
        sender_pid: ProcessId,
        target_pid: ProcessId,
        payload: ProcessIpcPayload,
    ) -> Self {
        Self {
            message_id,
            version: CURRENT_PROTOCOL_VERSION,
            sender_pid,
            target_pid,
            payload,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProtocolError {
    ProtocolVersionMismatch {
        expected: u32,
        actual: u32,
    },
    PayloadSizeExceeded {
        size_bytes: usize,
        max_bytes: usize,
    },
    MalformedJson(String),
    OriginSpoofingDetected {
        sender_site: String,
        message_site: String,
    },
}

impl fmt::Display for ProtocolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ProtocolVersionMismatch { expected, actual } => {
                write!(
                    f,
                    "IPC Protocol version mismatch: expected v{}, received v{}",
                    expected, actual
                )
            }
            Self::PayloadSizeExceeded {
                size_bytes,
                max_bytes,
            } => {
                write!(
                    f,
                    "IPC payload size {} exceeds limit {} bytes",
                    size_bytes, max_bytes
                )
            }
            Self::MalformedJson(s) => write!(f, "Malformed IPC JSON payload: {}", s),
            Self::OriginSpoofingDetected {
                sender_site,
                message_site,
            } => {
                write!(
                    f,
                    "Site isolation violation: sender site '{}' cannot issue request for site '{}'",
                    sender_site, message_site
                )
            }
        }
    }
}

impl std::error::Error for ProtocolError {}

/// Fuzz-safe parser and validator for incoming raw IPC byte streams.
pub fn parse_and_validate_envelope(
    raw_bytes: &[u8],
    max_payload_bytes: usize,
) -> Result<ProcessIpcEnvelope, ProtocolError> {
    if raw_bytes.len() > max_payload_bytes {
        return Err(ProtocolError::PayloadSizeExceeded {
            size_bytes: raw_bytes.len(),
            max_bytes: max_payload_bytes,
        });
    }

    let envelope: ProcessIpcEnvelope = serde_json::from_slice(raw_bytes)
        .map_err(|e| ProtocolError::MalformedJson(e.to_string()))?;

    // Version handshake enforcement
    if envelope.version != CURRENT_PROTOCOL_VERSION {
        return Err(ProtocolError::ProtocolVersionMismatch {
            expected: CURRENT_PROTOCOL_VERSION,
            actual: envelope.version,
        });
    }

    Ok(envelope)
}
