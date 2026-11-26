//! HTTP/2 Connection Manager and Multiplexer (RFC 7540).

use std::collections::HashMap;

use super::frame::{flags, FrameType, H2Error, H2Frame};
use super::stream::{H2Stream, StreamPriority, StreamState};
use crate::headers::HeaderMap;

/// HTTP/2 Settings parameters (RFC 7540 Section 6.5.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct H2Settings {
    pub header_table_size: u32,
    pub enable_push: bool,
    pub max_concurrent_streams: u32,
    pub initial_window_size: u32,
    pub max_frame_size: u32,
    pub max_header_list_size: u32,
}

impl Default for H2Settings {
    fn default() -> Self {
        Self {
            header_table_size: 4096,
            enable_push: false, // Clients typically disable push
            max_concurrent_streams: 100,
            initial_window_size: 65535,
            max_frame_size: 16384,
            max_header_list_size: 65536,
        }
    }
}

/// HTTP/2 Connection manager coordinating multiplexed streams.
pub struct H2Connection {
    pub next_stream_id: u32,
    pub streams: HashMap<u32, H2Stream>,
    pub local_settings: H2Settings,
    pub peer_settings: H2Settings,
    pub connection_send_window: i32,
    pub connection_recv_window: i32,
    pub is_goaway: bool,
    pub last_peer_stream_id: u32,
}

impl H2Connection {
    pub const INITIAL_CONNECTION_WINDOW: i32 = 65535;

    pub fn new() -> Self {
        Self {
            next_stream_id: 1, // Client initiated streams are odd (1, 3, 5...)
            streams: HashMap::new(),
            local_settings: H2Settings::default(),
            peer_settings: H2Settings::default(),
            connection_send_window: Self::INITIAL_CONNECTION_WINDOW,
            connection_recv_window: Self::INITIAL_CONNECTION_WINDOW,
            is_goaway: false,
            last_peer_stream_id: 0,
        }
    }

    /// Allocates a new client-initiated stream ID.
    pub fn open_stream(&mut self, priority: Option<StreamPriority>) -> Result<u32, H2Error> {
        if self.is_goaway {
            return Err(H2Error::ProtocolError(
                "Connection is terminating (GOAWAY)".to_string(),
            ));
        }
        let stream_id = self.next_stream_id;
        self.next_stream_id += 2;

        let mut stream = H2Stream::new(stream_id);
        if let Some(p) = priority {
            stream.priority = p;
        }
        self.streams.insert(stream_id, stream);
        Ok(stream_id)
    }

    /// Handles an incoming frame from the remote peer.
    pub fn handle_frame(&mut self, frame: &H2Frame) -> Result<Option<H2Frame>, H2Error> {
        match frame.frame_type {
            FrameType::Settings => {
                if frame.flags & flags::ACK == 0 {
                    // Apply peer settings and return ACK
                    self.parse_settings_payload(&frame.payload)?;
                    return Ok(Some(H2Frame::settings_ack()));
                }
                Ok(None)
            }
            FrameType::Ping => {
                if frame.flags & flags::ACK == 0 && frame.payload.len() == 8 {
                    let mut data = [0u8; 8];
                    data.copy_from_slice(&frame.payload[0..8]);
                    return Ok(Some(H2Frame::ping(data, true)));
                }
                Ok(None)
            }
            FrameType::WindowUpdate => {
                if frame.payload.len() >= 4 {
                    let increment = (((frame.payload[0] as u32) & 0x7F) << 24)
                        | ((frame.payload[1] as u32) << 16)
                        | ((frame.payload[2] as u32) << 8)
                        | (frame.payload[3] as u32);

                    if frame.stream_id == 0 {
                        self.connection_send_window += increment as i32;
                    } else if let Some(stream) = self.streams.get_mut(&frame.stream_id) {
                        stream.send_window += increment as i32;
                    }
                }
                Ok(None)
            }
            FrameType::Headers => {
                let end_stream = frame.flags & flags::END_STREAM != 0;
                if let Some(stream) = self.streams.get_mut(&frame.stream_id) {
                    // Header block decoding (pseudo-headers + standard headers)
                    let headers = Self::decode_mock_header_block(&frame.payload);
                    for (k, v) in headers.iter() {
                        if let Some(first_v) = v.first() {
                            stream.response_headers.set(k.as_str(), first_v);
                        }
                    }
                    if end_stream {
                        stream.end_stream_received = true;
                        stream.state = StreamState::Closed;
                    }
                }
                Ok(None)
            }
            FrameType::Data => {
                let end_stream = frame.flags & flags::END_STREAM != 0;
                self.connection_recv_window -= frame.payload.len() as i32;
                if let Some(stream) = self.streams.get_mut(&frame.stream_id) {
                    stream.on_recv_data(&frame.payload, end_stream);
                }
                // If connection window drops below threshold, generate WINDOW_UPDATE
                if self.connection_recv_window < 32768 {
                    let inc = 65535 - self.connection_recv_window;
                    self.connection_recv_window += inc;
                    return Ok(Some(H2Frame::window_update(0, inc as u32)));
                }
                Ok(None)
            }
            FrameType::RstStream => {
                if let Some(stream) = self.streams.get_mut(&frame.stream_id) {
                    stream.close();
                }
                Ok(None)
            }
            FrameType::GoAway => {
                self.is_goaway = true;
                if frame.payload.len() >= 4 {
                    self.last_peer_stream_id = (((frame.payload[0] as u32) & 0x7F) << 24)
                        | ((frame.payload[1] as u32) << 16)
                        | ((frame.payload[2] as u32) << 8)
                        | (frame.payload[3] as u32);
                }
                Ok(None)
            }
            _ => Ok(None),
        }
    }

    fn parse_settings_payload(&mut self, payload: &[u8]) -> Result<(), H2Error> {
        let mut idx = 0;
        while idx + 6 <= payload.len() {
            let id = ((payload[idx] as u16) << 8) | (payload[idx + 1] as u16);
            let val = ((payload[idx + 2] as u32) << 24)
                | ((payload[idx + 3] as u32) << 16)
                | ((payload[idx + 4] as u32) << 8)
                | (payload[idx + 5] as u32);

            match id {
                0x1 => self.peer_settings.header_table_size = val,
                0x2 => self.peer_settings.enable_push = val != 0,
                0x3 => self.peer_settings.max_concurrent_streams = val,
                0x4 => self.peer_settings.initial_window_size = val,
                0x5 => self.peer_settings.max_frame_size = val,
                0x6 => self.peer_settings.max_header_list_size = val,
                _ => {} // Unknown settings are ignored per spec
            }
            idx += 6;
        }
        Ok(())
    }

    /// Serializes mock/simple HTTP/2 headers block into frame payload.
    pub fn encode_headers_block(headers: &HeaderMap) -> Vec<u8> {
        let mut out = Vec::new();
        for (k, v) in headers.iter() {
            let k_bytes = k.as_str().as_bytes();
            for val in v {
                let v_bytes = val.as_bytes();
                out.push(k_bytes.len() as u8);
                out.extend_from_slice(k_bytes);
                out.push(v_bytes.len() as u8);
                out.extend_from_slice(v_bytes);
            }
        }
        out
    }

    /// Decodes mock/simple HTTP/2 headers block from frame payload.
    pub fn decode_mock_header_block(payload: &[u8]) -> HeaderMap {
        let mut headers = HeaderMap::new();
        let mut idx = 0;
        while idx < payload.len() {
            let k_len = payload[idx] as usize;
            idx += 1;
            if idx + k_len > payload.len() {
                break;
            }
            let k = String::from_utf8_lossy(&payload[idx..idx + k_len]).to_string();
            idx += k_len;
            if idx >= payload.len() {
                break;
            }
            let v_len = payload[idx] as usize;
            idx += 1;
            if idx + v_len > payload.len() {
                break;
            }
            let v = String::from_utf8_lossy(&payload[idx..idx + v_len]).to_string();
            idx += v_len;
            headers.set(k, v);
        }
        headers
    }
}

impl Default for H2Connection {
    fn default() -> Self {
        Self::new()
    }
}
