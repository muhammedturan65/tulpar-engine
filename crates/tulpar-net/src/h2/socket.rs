//! Live TCP Socket Transport for HTTP/2 (RFC 7540 / RFC 9113).

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

use super::connection::H2Connection;
use super::frame::{H2Error, H2Frame};

/// Standard HTTP/2 Client Connection Preface (RFC 7540 Section 3.5).
pub const H2_CLIENT_PREFACE: &[u8] = b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n";

/// Live HTTP/2 TCP socket connection and frame multiplexer.
pub struct H2SocketSession {
    stream: TcpStream,
    pub connection: H2Connection,
    read_buf: Vec<u8>,
}

impl H2SocketSession {
    /// Connects to a remote server over TCP and initiates the HTTP/2 connection preface.
    pub fn connect(addr: SocketAddr, timeout: Duration) -> Result<Self, H2Error> {
        let mut stream = TcpStream::connect_timeout(&addr, timeout)
            .map_err(|e| H2Error::ProtocolError(format!("TCP connect failed: {}", e)))?;
        stream
            .set_read_timeout(Some(timeout))
            .map_err(|e| H2Error::ProtocolError(e.to_string()))?;
        stream
            .set_write_timeout(Some(timeout))
            .map_err(|e| H2Error::ProtocolError(e.to_string()))?;

        // 1. Send client connection preface
        stream
            .write_all(H2_CLIENT_PREFACE)
            .map_err(|e| H2Error::ProtocolError(format!("Write preface failed: {}", e)))?;

        // 2. Send initial SETTINGS frame
        let initial_settings = H2Frame::settings(&[]);
        stream
            .write_all(&initial_settings.serialize())
            .map_err(|e| H2Error::ProtocolError(format!("Write settings failed: {}", e)))?;
        stream
            .flush()
            .map_err(|e| H2Error::ProtocolError(e.to_string()))?;

        Ok(Self {
            stream,
            connection: H2Connection::new(),
            read_buf: Vec::with_capacity(16384),
        })
    }

    /// Creates an active session from an already established TCP stream (e.g. after TLS ALPN negotiation).
    pub fn from_stream(stream: TcpStream) -> Self {
        Self {
            stream,
            connection: H2Connection::new(),
            read_buf: Vec::with_capacity(16384),
        }
    }

    /// Sends an HTTP/2 frame over the live TCP socket.
    pub fn send_frame(&mut self, frame: &H2Frame) -> Result<(), H2Error> {
        let bytes = frame.serialize();
        self.stream
            .write_all(&bytes)
            .map_err(|e| H2Error::ProtocolError(format!("Failed to write frame: {}", e)))?;
        self.stream
            .flush()
            .map_err(|e| H2Error::ProtocolError(format!("Failed to flush frame: {}", e)))?;
        Ok(())
    }

    /// Reads incoming frames from the TCP stream and processes them through `H2Connection`.
    /// Returns the next decoded frame received from peer.
    pub fn read_next_frame(&mut self) -> Result<H2Frame, H2Error> {
        let mut temp = [0u8; 4096];
        loop {
            // Check if we can parse a frame from the existing buffer
            if let Ok((frame, consumed)) = H2Frame::parse(&self.read_buf) {
                self.read_buf.drain(0..consumed);
                // Also let connection state machine handle it (e.g. SETTINGS ACK or PING)
                if let Some(resp) = self.connection.handle_frame(&frame)? {
                    self.send_frame(&resp)?;
                }
                return Ok(frame);
            }

            // Need more data from TCP socket
            let n = self
                .stream
                .read(&mut temp)
                .map_err(|e| H2Error::ProtocolError(format!("Read frame failed: {}", e)))?;
            if n == 0 {
                return Err(H2Error::ProtocolError("Peer closed TCP stream".to_string()));
            }
            self.read_buf.extend_from_slice(&temp[..n]);
        }
    }

    /// Closes the connection gracefully with a GOAWAY frame.
    pub fn close(&mut self, error_code: u32) -> Result<(), H2Error> {
        let goaway = H2Frame::goaway(0, error_code, b"Graceful close");
        self.send_frame(&goaway)?;
        self.connection.is_goaway = true;
        let _ = self.stream.shutdown(std::net::Shutdown::Both);
        Ok(())
    }
}
