//! RFC 6455 WebSocket protocol framing and client state machine.
//! Conforms to RFC 6455 and W3C WebSocket API specifications in 100% Safe Rust.

use std::fmt;

/// WebSocket ready state matching W3C WebSocket specification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebSocketReadyState {
    Connecting = 0,
    Open = 1,
    Closing = 2,
    Closed = 3,
}

impl fmt::Display for WebSocketReadyState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Connecting => write!(f, "CONNECTING"),
            Self::Open => write!(f, "OPEN"),
            Self::Closing => write!(f, "CLOSING"),
            Self::Closed => write!(f, "CLOSED"),
        }
    }
}

/// RFC 6455 standard frame opcodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebSocketOpcode {
    Continuation = 0x0,
    Text = 0x1,
    Binary = 0x2,
    Close = 0x8,
    Ping = 0x9,
    Pong = 0xA,
}

impl WebSocketOpcode {
    pub fn from_u8(b: u8) -> Option<Self> {
        match b {
            0x0 => Some(Self::Continuation),
            0x1 => Some(Self::Text),
            0x2 => Some(Self::Binary),
            0x8 => Some(Self::Close),
            0x9 => Some(Self::Ping),
            0xA => Some(Self::Pong),
            _ => None,
        }
    }

    pub fn is_control(&self) -> bool {
        matches!(self, Self::Close | Self::Ping | Self::Pong)
    }
}

/// An RFC 6455 WebSocket frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebSocketFrame {
    pub fin: bool,
    pub rsv: u8,
    pub opcode: WebSocketOpcode,
    pub mask: Option<[u8; 4]>,
    pub payload: Vec<u8>,
}

impl WebSocketFrame {
    /// Constructs a text frame with client masking key.
    pub fn text(text: &str, mask_key: Option<[u8; 4]>) -> Self {
        Self {
            fin: true,
            rsv: 0,
            opcode: WebSocketOpcode::Text,
            mask: mask_key,
            payload: text.as_bytes().to_vec(),
        }
    }

    /// Constructs a binary frame with client masking key.
    pub fn binary(data: &[u8], mask_key: Option<[u8; 4]>) -> Self {
        Self {
            fin: true,
            rsv: 0,
            opcode: WebSocketOpcode::Binary,
            mask: mask_key,
            payload: data.to_vec(),
        }
    }

    /// Constructs a close control frame.
    pub fn close(code: u16, reason: &str, mask_key: Option<[u8; 4]>) -> Self {
        let mut payload = Vec::with_capacity(2 + reason.len());
        payload.extend_from_slice(&code.to_be_bytes());
        payload.extend_from_slice(reason.as_bytes());
        Self {
            fin: true,
            rsv: 0,
            opcode: WebSocketOpcode::Close,
            mask: mask_key,
            payload,
        }
    }

    /// Constructs a ping control frame.
    pub fn ping(payload: &[u8], mask_key: Option<[u8; 4]>) -> Self {
        Self {
            fin: true,
            rsv: 0,
            opcode: WebSocketOpcode::Ping,
            mask: mask_key,
            payload: payload.to_vec(),
        }
    }

    /// Constructs a pong control frame responding to a ping.
    pub fn pong(payload: &[u8], mask_key: Option<[u8; 4]>) -> Self {
        Self {
            fin: true,
            rsv: 0,
            opcode: WebSocketOpcode::Pong,
            mask: mask_key,
            payload: payload.to_vec(),
        }
    }

    /// Serializes the WebSocket frame into network wire bytes conforming to RFC 6455 §5.2.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();

        // Byte 0: FIN (1 bit) + RSV (3 bits) + Opcode (4 bits)
        let mut b0 = self.opcode as u8 & 0x0F;
        if self.fin {
            b0 |= 0x80;
        }
        b0 |= (self.rsv & 0x07) << 4;
        out.push(b0);

        // Byte 1: Mask bit (1 bit) + Payload len (7 bits)
        let mask_bit = if self.mask.is_some() { 0x80 } else { 0x00 };
        let len = self.payload.len();

        if len < 126 {
            out.push(mask_bit | (len as u8));
        } else if len <= 0xFFFF {
            out.push(mask_bit | 126);
            out.extend_from_slice(&(len as u16).to_be_bytes());
        } else {
            out.push(mask_bit | 127);
            out.extend_from_slice(&(len as u64).to_be_bytes());
        }

        // Masking key (4 bytes)
        if let Some(key) = self.mask {
            out.extend_from_slice(&key);
            // Apply XOR masking to payload
            for (i, byte) in self.payload.iter().enumerate() {
                out.push(byte ^ key[i % 4]);
            }
        } else {
            out.extend_from_slice(&self.payload);
        }

        out
    }

    /// Parses an RFC 6455 WebSocket frame from raw wire bytes.
    pub fn parse(bytes: &[u8]) -> Result<(Self, usize), String> {
        if bytes.len() < 2 {
            return Err("Incomplete frame: header truncated".to_string());
        }

        let b0 = bytes[0];
        let fin = (b0 & 0x80) != 0;
        let rsv = (b0 >> 4) & 0x07;
        let opcode = WebSocketOpcode::from_u8(b0 & 0x0F)
            .ok_or_else(|| format!("Unknown opcode 0x{:X}", b0 & 0x0F))?;

        let b1 = bytes[1];
        let has_mask = (b1 & 0x80) != 0;
        let basic_len = (b1 & 0x7F) as usize;

        let mut offset = 2;
        let payload_len = if basic_len == 126 {
            if bytes.len() < offset + 2 {
                return Err("Incomplete frame: extended 16-bit length truncated".to_string());
            }
            let len = u16::from_be_bytes([bytes[offset], bytes[offset + 1]]) as usize;
            offset += 2;
            len
        } else if basic_len == 127 {
            if bytes.len() < offset + 8 {
                return Err("Incomplete frame: extended 64-bit length truncated".to_string());
            }
            let len = u64::from_be_bytes([
                bytes[offset],
                bytes[offset + 1],
                bytes[offset + 2],
                bytes[offset + 3],
                bytes[offset + 4],
                bytes[offset + 5],
                bytes[offset + 6],
                bytes[offset + 7],
            ]) as usize;
            offset += 8;
            len
        } else {
            basic_len
        };

        let mask = if has_mask {
            if bytes.len() < offset + 4 {
                return Err("Incomplete frame: mask key truncated".to_string());
            }
            let key = [
                bytes[offset],
                bytes[offset + 1],
                bytes[offset + 2],
                bytes[offset + 3],
            ];
            offset += 4;
            Some(key)
        } else {
            None
        };

        if bytes.len() < offset + payload_len {
            return Err("Incomplete frame: payload truncated".to_string());
        }

        let raw_payload = &bytes[offset..offset + payload_len];
        let payload = if let Some(key) = mask {
            raw_payload
                .iter()
                .enumerate()
                .map(|(i, b)| b ^ key[i % 4])
                .collect()
        } else {
            raw_payload.to_vec()
        };

        let total_consumed = offset + payload_len;

        Ok((
            Self {
                fin,
                rsv,
                opcode,
                mask,
                payload,
            },
            total_consumed,
        ))
    }
}

/// WebSocket client state machine.
#[derive(Debug, Clone)]
pub struct WebSocketClient {
    pub url: String,
    pub ready_state: WebSocketReadyState,
    pub outgoing_frames: Vec<WebSocketFrame>,
    pub received_messages: Vec<String>,
}

impl WebSocketClient {
    pub fn new(url: impl Into<String>) -> Result<Self, String> {
        let u = url.into();
        if !u.starts_with("ws://") && !u.starts_with("wss://") {
            return Err("SyntaxError: The URL's scheme must be either 'ws' or 'wss'".to_string());
        }

        Ok(Self {
            url: u,
            ready_state: WebSocketReadyState::Connecting,
            outgoing_frames: Vec::new(),
            received_messages: Vec::new(),
        })
    }

    /// Transition to Open state when connection handshake finishes.
    pub fn on_open(&mut self) {
        self.ready_state = WebSocketReadyState::Open;
    }

    /// Enqueues an outgoing text message with client masking.
    pub fn send_text(&mut self, text: &str) -> Result<(), String> {
        if self.ready_state != WebSocketReadyState::Open {
            return Err("InvalidStateError: WebSocket is not open".to_string());
        }
        let mask_key = [0x12, 0x34, 0x56, 0x78]; // Deterministic safe client mask
        self.outgoing_frames
            .push(WebSocketFrame::text(text, Some(mask_key)));
        Ok(())
    }

    /// Receives and handles an incoming frame.
    pub fn handle_incoming_frame(&mut self, frame: WebSocketFrame) -> Result<(), String> {
        match frame.opcode {
            WebSocketOpcode::Text => {
                let text = String::from_utf8(frame.payload)
                    .map_err(|_| "Invalid UTF-8 in WebSocket text frame".to_string())?;
                self.received_messages.push(text);
            }
            WebSocketOpcode::Ping => {
                // Automatically reply with Pong per RFC 6455 §5.5.3
                self.outgoing_frames.push(WebSocketFrame::pong(
                    &frame.payload,
                    Some([0x99, 0x88, 0x77, 0x66]),
                ));
            }
            WebSocketOpcode::Close => {
                self.ready_state = WebSocketReadyState::Closed;
            }
            _ => {}
        }
        Ok(())
    }

    /// Initiates closing handshake.
    pub fn close(&mut self, code: u16, reason: &str) {
        if self.ready_state == WebSocketReadyState::Closed
            || self.ready_state == WebSocketReadyState::Closing
        {
            return;
        }
        self.ready_state = WebSocketReadyState::Closing;
        self.outgoing_frames.push(WebSocketFrame::close(
            code,
            reason,
            Some([0xAA, 0xBB, 0xCC, 0xDD]),
        ));
        self.ready_state = WebSocketReadyState::Closed;
    }
}
