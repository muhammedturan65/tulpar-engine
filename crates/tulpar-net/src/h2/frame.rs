//! HTTP/2 Frame parsing and binary serialization (RFC 7540).

use std::fmt;

/// HTTP/2 Frame Types (RFC 7540 Section 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum FrameType {
    Data = 0x0,
    Headers = 0x1,
    Priority = 0x2,
    RstStream = 0x3,
    Settings = 0x4,
    PushPromise = 0x5,
    Ping = 0x6,
    GoAway = 0x7,
    WindowUpdate = 0x8,
    Continuation = 0x9,
    Unknown(u8),
}

impl From<u8> for FrameType {
    fn from(byte: u8) -> Self {
        match byte {
            0x0 => Self::Data,
            0x1 => Self::Headers,
            0x2 => Self::Priority,
            0x3 => Self::RstStream,
            0x4 => Self::Settings,
            0x5 => Self::PushPromise,
            0x6 => Self::Ping,
            0x7 => Self::GoAway,
            0x8 => Self::WindowUpdate,
            0x9 => Self::Continuation,
            other => Self::Unknown(other),
        }
    }
}

impl From<FrameType> for u8 {
    fn from(ft: FrameType) -> Self {
        match ft {
            FrameType::Data => 0x0,
            FrameType::Headers => 0x1,
            FrameType::Priority => 0x2,
            FrameType::RstStream => 0x3,
            FrameType::Settings => 0x4,
            FrameType::PushPromise => 0x5,
            FrameType::Ping => 0x6,
            FrameType::GoAway => 0x7,
            FrameType::WindowUpdate => 0x8,
            FrameType::Continuation => 0x9,
            FrameType::Unknown(other) => other,
        }
    }
}

/// HTTP/2 Frame Flags.
pub mod flags {
    pub const END_STREAM: u8 = 0x1;
    pub const ACK: u8 = 0x1;
    pub const END_HEADERS: u8 = 0x4;
    pub const PADDED: u8 = 0x8;
    pub const PRIORITY: u8 = 0x20;
}

/// HTTP/2 Frame Header (9 octets) + Payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct H2Frame {
    pub length: u32,
    pub frame_type: FrameType,
    pub flags: u8,
    pub stream_id: u32,
    pub payload: Vec<u8>,
}

impl H2Frame {
    pub const HEADER_LEN: usize = 9;

    pub fn new(frame_type: FrameType, flags: u8, stream_id: u32, payload: Vec<u8>) -> Self {
        Self {
            length: payload.len() as u32,
            frame_type,
            flags,
            stream_id: stream_id & 0x7FFFFFFF, // 31-bit stream identifier
            payload,
        }
    }

    /// Serializes the frame into binary HTTP/2 wire format.
    pub fn serialize(&self) -> Vec<u8> {
        let mut buf = Vec::with_capacity(Self::HEADER_LEN + self.payload.len());
        // 24-bit length
        buf.push(((self.length >> 16) & 0xFF) as u8);
        buf.push(((self.length >> 8) & 0xFF) as u8);
        buf.push((self.length & 0xFF) as u8);
        // Type
        buf.push(self.frame_type.into());
        // Flags
        buf.push(self.flags);
        // 31-bit Stream ID (R bit = 0)
        let s_id = self.stream_id & 0x7FFFFFFF;
        buf.push(((s_id >> 24) & 0x7F) as u8);
        buf.push(((s_id >> 16) & 0xFF) as u8);
        buf.push(((s_id >> 8) & 0xFF) as u8);
        buf.push((s_id & 0xFF) as u8);
        // Payload
        buf.extend_from_slice(&self.payload);
        buf
    }

    /// Deserializes an HTTP/2 frame from raw bytes.
    pub fn parse(bytes: &[u8]) -> Result<(Self, usize), H2Error> {
        if bytes.len() < Self::HEADER_LEN {
            return Err(H2Error::IncompleteFrame);
        }

        let length = ((bytes[0] as u32) << 16) | ((bytes[1] as u32) << 8) | (bytes[2] as u32);
        let frame_type = FrameType::from(bytes[3]);
        let flags = bytes[4];
        let stream_id = (((bytes[5] as u32) & 0x7F) << 24)
            | ((bytes[6] as u32) << 16)
            | ((bytes[7] as u32) << 8)
            | (bytes[8] as u32);

        let total_len = Self::HEADER_LEN + length as usize;
        if bytes.len() < total_len {
            return Err(H2Error::IncompleteFrame);
        }

        let payload = bytes[Self::HEADER_LEN..total_len].to_vec();

        Ok((
            Self {
                length,
                frame_type,
                flags,
                stream_id,
                payload,
            },
            total_len,
        ))
    }

    /// Creates a client connection preface (PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n).
    pub fn client_preface() -> &'static [u8] {
        b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n"
    }

    /// Creates a SETTINGS frame with optional identifier/value pairs.
    pub fn settings(params: &[(u16, u32)]) -> Self {
        let mut payload = Vec::with_capacity(params.len() * 6);
        for &(id, val) in params {
            payload.push(((id >> 8) & 0xFF) as u8);
            payload.push((id & 0xFF) as u8);
            payload.push(((val >> 24) & 0xFF) as u8);
            payload.push(((val >> 16) & 0xFF) as u8);
            payload.push(((val >> 8) & 0xFF) as u8);
            payload.push((val & 0xFF) as u8);
        }
        Self::new(FrameType::Settings, 0, 0, payload)
    }

    /// Creates a DATA frame.
    pub fn data(stream_id: u32, payload: Vec<u8>, flags: u8) -> Self {
        Self::new(FrameType::Data, flags, stream_id, payload)
    }

    /// Creates a HEADERS frame.
    pub fn headers(stream_id: u32, payload: Vec<u8>, flags: u8, _priority: Option<()>) -> Self {
        Self::new(FrameType::Headers, flags, stream_id, payload)
    }

    /// Creates a SETTINGS frame with empty/default settings.
    pub fn settings_ack() -> Self {
        Self::new(FrameType::Settings, flags::ACK, 0, Vec::new())
    }

    /// Creates a WINDOW_UPDATE frame.
    pub fn window_update(stream_id: u32, increment: u32) -> Self {
        let mut payload = Vec::with_capacity(4);
        let inc = increment & 0x7FFFFFFF;
        payload.push(((inc >> 24) & 0x7F) as u8);
        payload.push(((inc >> 16) & 0xFF) as u8);
        payload.push(((inc >> 8) & 0xFF) as u8);
        payload.push((inc & 0xFF) as u8);
        Self::new(FrameType::WindowUpdate, 0, stream_id, payload)
    }

    /// Creates a PING frame (8 octets payload).
    pub fn ping(opaque_data: [u8; 8], is_ack: bool) -> Self {
        let flags = if is_ack { flags::ACK } else { 0 };
        Self::new(FrameType::Ping, flags, 0, opaque_data.to_vec())
    }

    /// Creates a GOAWAY frame.
    pub fn goaway(last_stream_id: u32, error_code: u32, debug_data: &[u8]) -> Self {
        let mut payload = Vec::with_capacity(8 + debug_data.len());
        let s_id = last_stream_id & 0x7FFFFFFF;
        payload.push(((s_id >> 24) & 0x7F) as u8);
        payload.push(((s_id >> 16) & 0xFF) as u8);
        payload.push(((s_id >> 8) & 0xFF) as u8);
        payload.push((s_id & 0xFF) as u8);

        payload.push(((error_code >> 24) & 0xFF) as u8);
        payload.push(((error_code >> 16) & 0xFF) as u8);
        payload.push(((error_code >> 8) & 0xFF) as u8);
        payload.push((error_code & 0xFF) as u8);

        payload.extend_from_slice(debug_data);
        Self::new(FrameType::GoAway, 0, 0, payload)
    }
}

/// HTTP/2 protocol error types.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum H2Error {
    IncompleteFrame,
    FrameSizeError,
    ProtocolError(String),
    StreamClosed(u32),
    FlowControlError,
    RefusedStream(u32),
}

impl fmt::Display for H2Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::IncompleteFrame => write!(f, "Incomplete HTTP/2 frame"),
            Self::FrameSizeError => write!(f, "Frame size exceeds maximum allowed size"),
            Self::ProtocolError(msg) => write!(f, "HTTP/2 protocol error: {}", msg),
            Self::StreamClosed(id) => write!(f, "Stream {} is closed", id),
            Self::FlowControlError => write!(f, "Flow control window underflow or overflow"),
            Self::RefusedStream(id) => write!(f, "Stream {} was refused by remote peer", id),
        }
    }
}

impl std::error::Error for H2Error {}
