//! HTTP/2 Stream State Machine and Prioritization (RFC 7540 Section 5).

use crate::headers::HeaderMap;

/// HTTP/2 Stream States (RFC 7540 Section 5.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamState {
    Idle,
    ReservedLocal,
    ReservedRemote,
    Open,
    HalfClosedLocal,
    HalfClosedRemote,
    Closed,
}

/// HTTP/2 Stream Prioritization info (RFC 7540 Section 5.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamPriority {
    pub exclusive: bool,
    pub stream_dependency: u32,
    pub weight: u8,
}

impl Default for StreamPriority {
    fn default() -> Self {
        Self {
            exclusive: false,
            stream_dependency: 0,
            weight: 16, // Default weight 16 per RFC 7540
        }
    }
}

/// Managed HTTP/2 Stream representation.
#[derive(Debug, Clone)]
pub struct H2Stream {
    pub stream_id: u32,
    pub state: StreamState,
    pub priority: StreamPriority,
    pub send_window: i32,
    pub recv_window: i32,
    pub request_headers: HeaderMap,
    pub response_headers: HeaderMap,
    pub response_body: Vec<u8>,
    pub end_stream_received: bool,
}

impl H2Stream {
    pub const INITIAL_WINDOW_SIZE: i32 = 65535;

    pub fn new(stream_id: u32) -> Self {
        Self {
            stream_id,
            state: StreamState::Idle,
            priority: StreamPriority::default(),
            send_window: Self::INITIAL_WINDOW_SIZE,
            recv_window: Self::INITIAL_WINDOW_SIZE,
            request_headers: HeaderMap::new(),
            response_headers: HeaderMap::new(),
            response_body: Vec::new(),
            end_stream_received: false,
        }
    }

    /// Transitions state on sending request headers.
    pub fn on_send_headers(&mut self, end_stream: bool) {
        self.state = match self.state {
            StreamState::Idle => {
                if end_stream {
                    StreamState::HalfClosedLocal
                } else {
                    StreamState::Open
                }
            }
            StreamState::ReservedLocal => StreamState::HalfClosedRemote,
            other => other,
        };
    }

    /// Transitions state on receiving response headers or data.
    pub fn on_recv_data(&mut self, data: &[u8], end_stream: bool) {
        self.response_body.extend_from_slice(data);
        self.recv_window -= data.len() as i32;
        if end_stream {
            self.end_stream_received = true;
            self.state = match self.state {
                StreamState::Open => StreamState::HalfClosedRemote,
                StreamState::HalfClosedLocal => StreamState::Closed,
                other => other,
            };
        }
    }

    /// Resets the stream with error code.
    pub fn close(&mut self) {
        self.state = StreamState::Closed;
    }

    pub fn is_closed(&self) -> bool {
        self.state == StreamState::Closed
    }
}
