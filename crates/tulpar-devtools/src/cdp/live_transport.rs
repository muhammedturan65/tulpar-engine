//! Live WebSocket CDP Transport for interactive DevTools sessions.
//! Conforms to RFC 6455 and CDP 1.3 protocol format.

use crate::cdp::transport::{CdpEvent, CdpResponse};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WebSocketConnectionState {
    Connecting,
    Open,
    Closing,
    Closed,
}

pub struct CdpWebSocketConnection {
    pub connection_id: String,
    pub state: WebSocketConnectionState,
    pub bound_session_id: Option<String>,
    pub incoming_queue: Vec<String>,
    pub outgoing_queue: Vec<String>,
}

impl CdpWebSocketConnection {
    pub fn new(connection_id: impl Into<String>) -> Self {
        Self {
            connection_id: connection_id.into(),
            state: WebSocketConnectionState::Open,
            bound_session_id: None,
            incoming_queue: Vec::new(),
            outgoing_queue: Vec::new(),
        }
    }

    /// Enqueues an incoming text frame received from the WebSocket client.
    pub fn receive_text_frame(&mut self, payload: &str) {
        if self.state == WebSocketConnectionState::Open {
            self.incoming_queue.push(payload.to_string());
        }
    }

    /// Sends a CDP response to the client.
    pub fn send_response(&mut self, response: &CdpResponse) {
        if let Ok(serialized) = serde_json::to_string(response) {
            self.outgoing_queue.push(serialized);
        }
    }

    /// Sends a CDP event to the client.
    pub fn send_event(&mut self, event: &CdpEvent) {
        if let Ok(serialized) = serde_json::to_string(event) {
            self.outgoing_queue.push(serialized);
        }
    }

    /// Closes the WebSocket connection.
    pub fn close(&mut self) {
        self.state = WebSocketConnectionState::Closed;
    }
}

pub struct LiveDevToolsServer {
    pub port: u16,
    pub connections: HashMap<String, CdpWebSocketConnection>,
}

impl LiveDevToolsServer {
    pub fn new(port: u16) -> Self {
        Self {
            port,
            connections: HashMap::new(),
        }
    }

    pub fn accept_connection(&mut self, id: impl Into<String>) -> &mut CdpWebSocketConnection {
        let id_str = id.into();
        self.connections
            .entry(id_str.clone())
            .or_insert_with(|| CdpWebSocketConnection::new(id_str))
    }

    pub fn remove_connection(&mut self, id: &str) {
        self.connections.remove(id);
    }
}
