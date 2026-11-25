//! Chrome DevTools Protocol (CDP) JSON-RPC 2.0 Transport & Schema.
//!
//! Conforms to CDP 1.3 message format:
//! - Requests carry `id`, `method`, optional `params`, and optional `sessionId`.
//! - Responses carry `id`, `result`, optional `error`, and optional `sessionId`.
//! - Events carry `method`, `params`, and optional `sessionId`.

use serde::{Deserialize, Serialize};

pub const CDP_PROTOCOL_VERSION: &str = "1.3";
pub const CDP_PRODUCT_NAME: &str = "Tulpar/0.1.0";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CdpRequest {
    pub id: u64,
    pub method: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub params: Option<serde_json::Value>,
    #[serde(rename = "sessionId", default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CdpResponse {
    pub id: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<CdpError>,
    #[serde(rename = "sessionId", default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
}

impl CdpResponse {
    pub fn success(id: u64, result: serde_json::Value, session_id: Option<String>) -> Self {
        Self {
            id,
            result: Some(result),
            error: None,
            session_id,
        }
    }

    pub fn error(id: u64, error: CdpError, session_id: Option<String>) -> Self {
        Self {
            id,
            result: None,
            error: Some(error),
            session_id,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CdpEvent {
    pub method: String,
    pub params: serde_json::Value,
    #[serde(rename = "sessionId", default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CdpError {
    pub code: i32,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<String>,
}

impl CdpError {
    pub fn new(code: i32, message: &str) -> Self {
        Self {
            code,
            message: message.to_string(),
            data: None,
        }
    }

    pub fn method_not_found(method: &str) -> Self {
        Self {
            code: -32601,
            message: format!("'{}' wasn't found", method),
            data: Some("Unsupported CDP method".to_string()),
        }
    }

    pub fn invalid_params(msg: &str) -> Self {
        Self {
            code: -32602,
            message: format!("Invalid parameters: {}", msg),
            data: None,
        }
    }

    pub fn parse_error(msg: &str) -> Self {
        Self {
            code: -32700,
            message: format!("Parse error: {}", msg),
            data: None,
        }
    }

    pub fn security_violation(msg: &str) -> Self {
        Self {
            code: -32001,
            message: format!("Security violation: {}", msg),
            data: Some("Target access denied by Tulpar Security policy".to_string()),
        }
    }
}
